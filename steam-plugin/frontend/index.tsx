import { definePlugin, DialogButton, Field } from "millennium";
import { useEffect, useSyncExternalStore, useState, type ComponentType } from "react";

type Session = {
  active?: boolean;
  library_appid?: number | null;
  launch_attempt?: string;
  overlay_appid?: number | null;
  group_id?: number;
  status?: string;
  error?: string;
  motion?: boolean;
  bitrate?: number;
};

type ActionResult = { ok?: boolean; error?: string };
type NativeWindowProps = { groupID: number; rpfControls?: React.ReactNode };

let current: Session = {};
const listeners = new Set<() => void>();
const subscribe = (notify: () => void) => { listeners.add(notify); return () => { listeners.delete(notify); }; };
const snapshot = () => current;
function useSession() { return useSyncExternalStore(subscribe, snapshot); }

let pollOwners = 0;
let stateRequest: Promise<void> | undefined;
let pollTimer: ReturnType<typeof setTimeout> | undefined;
function refreshSession() {
  if (stateRequest) return;
  clearTimeout(pollTimer);
  stateRequest = (async () => {
    try {
      const next = await backend.overlay_state() as Session;
      if (pollOwners && JSON.stringify(next) !== JSON.stringify(current)) {
        current = next;
        listeners.forEach(notify => notify());
      }
    } catch {
      // Keep the last observation while the backend reconnects.
    }
  })().finally(() => {
    stateRequest = undefined;
    if (pollOwners) pollTimer = setTimeout(refreshSession, 1000);
  });
}
function watchSession() {
  pollOwners++;
  refreshSession();
  return () => { if (--pollOwners === 0) clearTimeout(pollTimer); };
}

function belongsTo(session: Session, id: unknown) {
  const value = String(id);
  return [session.library_appid, session.overlay_appid].some(appid =>
    typeof appid === "number" && appid > 0 && (String(appid) === value || String(appid | 0) === value ||
      String((BigInt(appid) << 32n) | 0x02000000n) === value));
}
function isHosting(id: unknown) { return !!current.active && belongsTo(current, id); }

function LibraryButton({ appid, ready, icon: Icon }: { appid: number; ready: boolean; icon?: ComponentType }) {
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<{attempt: string; appid: number; message: string}>();
  const session = useSession();
  const selected = session.library_appid === (appid >>> 0);
  useEffect(() => {
    if (failure && failure.attempt === session.launch_attempt) setFailure(undefined);
  }, [failure, session.launch_attempt]);
  const problem = (selected && session.error) || (failure?.appid === appid && failure.attempt !== session.launch_attempt ? failure.message : "");
  if (!ready && !selected) return null;
  async function launch() {
    setBusy(true);
    setFailure(undefined);
    const attempt = Array.from(crypto.getRandomValues(new Uint8Array(16)), byte => byte.toString(16).padStart(2, "0")).join("");
    try {
      const result = await backend.library_launch(String(appid >>> 0), attempt) as ActionResult;
      if (!result.ok) setFailure({ appid, attempt, message: result.error || "Could not launch Remote Play Together." });
    } catch {
      // A lost reply can arrive after Steam has already ended a successful session.
      // The worker retains this attempt ID in its final state.
      const observed = await backend.overlay_state().catch(() => snapshot()) as Session;
      if (observed.launch_attempt === attempt) return;
      setFailure({ appid, attempt, message: "Steam could not confirm that Remote Play Together started." });
    } finally {
      setBusy(false);
    }
  }
  const label = "Launch with Remote Play Together";
  return <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
    <button type="button" title={label} aria-label={label} disabled={busy || !ready || !!session.active}
      style={{ color: "inherit", background: "rgba(103,193,245,.16)", border: 0,
        borderRadius: 3, padding: "6px 9px", cursor: "pointer" }}
      onClick={event => { event.stopPropagation(); void launch(); }}>
      <span aria-hidden="true" style={{ display: "block", width: 22, height: 22 }}>{Icon ? <Icon /> : "RPT"}</span>
    </button>
    {problem && <small role="alert">{problem}</small>}
    {selected && session.active && !session.group_id && <small role="status">{session.status}</small>}
  </div>;
}

function useOverlayAction() {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  async function act(action: string) {
    setBusy(true);
    setError("");
    try {
      const result = await backend.overlay_action(action) as ActionResult;
      if (!result.ok) throw Error(result.error || "Steam could not apply the setting.");
      refreshSession();
      return true;
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "Steam could not apply the setting.");
      return false;
    } finally {
      setBusy(false);
    }
  }
  return { act, busy, error };
}

function HostBitrate() {
  const { bitrate } = useSession();
  useEffect(watchSession, []);
  const [draft, setDraft] = useState<string>();
  const { act, busy, error } = useOverlayAction();
  const valid = draft !== undefined && /^\d{1,3}$/.test(draft) && Number(draft) <= 250;
  return <Field label="RPT host bitrate per guest" description="Mbps for the next RPF session. 0 uses Steam’s setting.">
    <input aria-label="Host bitrate per guest in Mbps" type="number" min={0} max={250}
      value={draft ?? bitrate ?? 0} onChange={e => setDraft(e.target.value)} />
    <DialogButton disabled={busy || !valid} onClick={async () => {
      if (valid && await act(`bitrate-${Number(draft)}`)) setDraft(undefined);
    }}>Save</DialogButton>
    {error && <small role="alert">{error}</small>}
  </Field>;
}

function HostMotion({ groupID }: { groupID: number }) {
  const session = useSession();
  useEffect(watchSession, []);
  const { act, busy, error } = useOverlayAction();
  if (!groupID || !session.active || session.group_id !== groupID) return null;
  return <label title="Forward motion from guest controllers for this session">
    <input type="checkbox" checked={!!session.motion} disabled={busy}
      onChange={e => void act(e.target.checked ? "motion-on" : "motion-off")} /> Motion
    {error && <small role="alert">{error}</small>}
  </label>;
}

function HostWindow({ native: NativeWindow, groupID, appid }: { native: ComponentType<NativeWindowProps>; groupID: number; appid: number }) {
  const session = useSession();
  useEffect(watchSession, []);
  const { act, busy, error: actionError } = useOverlayAction();
  const sameGroup = groupID > 0 && groupID === session.group_id;
  if (!session.active || (!sameGroup && !belongsTo(session, appid))) return <NativeWindow groupID={groupID} />;
  const error = actionError || session.error;
  const settings = <div style={{ display: "grid", gap: 8, padding: "4px 0" }}>
    {error && <div role="alert">{error}</div>}
    {session.active && !session.group_id && <div role="status">{session.status}</div>}
    <HostBitrate />
    <DialogButton disabled={busy} onClick={() => void act("stop")}>End session</DialogButton>
  </div>;
  return <NativeWindow groupID={session.group_id || groupID} rpfControls={settings} />;
}

/** @ffi */
export const rpfOverlay = { isHosting, HostWindow, LibraryButton, HostBitrate, HostMotion };

export default definePlugin(() => ({
  title: "RemotePlayForever Overlay",
  onDismount: watchSession(),
}));
