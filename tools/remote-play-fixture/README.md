# Testing a Linux guest controller on a Mac host

This fixture sends a known button sequence from a Linux Steam Link guest. A small Metal game on the Mac logs each button delivered by the host through GameController or HID. It can run on two machines or with the Linux guest in a VM that supports graphics and uinput.

1. On Linux, run `python3 guest_gamepad.py` in a terminal with write access to `/dev/uinput`. Leave it running. Launch Valve's Steam Link as the ordinary desktop user with read access to the new controller in `/dev/input`. In a container setup, the producer needs the uinput device and the player needs the resulting event device.
2. From the RPF checkout on the Mac, compile and launch the game:

   ```sh
   xcrun clang -fobjc-arc tools/remote-play-fixture/host_game.m \
     -framework AppKit -framework GameController -framework MetalKit -framework Metal \
     -framework QuartzCore -framework IOKit -o /tmp/rpf-controller-test
   cargo run --locked -- --cli --run /tmp/rpf-controller-test
   ```

3. Join the host's invite from the Linux guest. Approve capture on the Mac when prompted. Dismiss Steam Link's welcome screen and enable controller access for the guest on the host. Close the host overlay and focus the green game window. If running the guest on the same physical machine, send the sequence from the guest terminal with a short delay so the player can regain focus.
4. Press Enter in the producer terminal. Check the host terminal for four press/release pairs on the same guest controller. The first and third buttons should match (A, B, A, X). Repeat with other controllers idle. A successful run includes the guest seeing the green frame, an overlay-loaded message, and the host game logging the sequence. The fixture reads GameController face buttons and raw HID gamepad buttons. It excludes Apple's synthetic HID duplicates during matching. A device named `GamePad-1` can exist even with Steam closed. Use the repeated input sequence to identify the guest.
5. To test guest management separately, open the host Steam overlay, change the guest's controller permission, return focus to the game and repeat. With access disabled, the game should receive no button events. With access restored, the sequence should return. End the RPF session and verify the guest disconnects.

When a run fails, record the host and guest versions, the message on the guest, and the last stage that passed. Keep invite links and account details out of shared test logs.

For motion, use a guest controller with a gyro. Alternate rotation and rest while running `cargo test live_motion_socket -- --ignored --nocapture` on the signed-in host. The test requires the gyro on the same guest slot to change by more than 1 degree/s. The Xbox button fixture has no sensor. A motion test can use a virtual DualShock 4 with a known gyro sequence, verified separately with SDL on the guest.
