# Optional Settings and Home shortcuts for Mahta

The Mahta hook can launch an app ID but cannot pass Overlay launch parameters.
Two small, hidden relay apps reuse Lumen's existing gear and Home routes. They do
not replace, reinstall or restart Mahta or change LG Input Hook. The optional
Mahta mode manages only Settings (139) and Home (773); it leaves GUIDE, LIST and
other bindings alone.

- Settings opens Lumen's Control Center when Lumen is in front and Overlay Quick
  Settings over other apps. The same route should close an open Quick panel.
- Home opens Overlay Dock over another app, and a second Home from the Dock opens
  Lumen Home. While the Overlay screensaver is showing, Home dismisses it just
  as it did before.
- Turning off Quick Settings or Dock in **Settings → Side Apps** releases only
  that button. A prior custom binding is restored; an older Lumen-only gear or
  Dock binding is removed instead. An independent Home takeover is unaffected.
  A newer mapping saved elsewhere is never overwritten on release.
- This adds no separate long-press action for Settings. Leave Quick Settings off
  if the stock LG long press is required.

## Opt-in

Build the two separate companion IPKs using
`sh tools/build_mahta_shortcuts.sh` and install them alongside Lumen Native and
Overlay. Update **Settings → System → TV scripts** first. Installing the packages
alone does not claim the buttons. To activate, run
`sh /var/lib/homehook/home-setup.sh mahta-keys on` on the TV. To switch both
off, use the same command with `off`. The running Lumen watcher applies the
changes on its next check; neither command restarts the TV or the input daemon.
After turning the mode off, the companion apps may be removed.

Before relying on this integration, verify both buttons on the target TV from
Lumen and over HDMI, the second press, a foreground change, and each Side Apps
switch. The original one-button Mahta trial used a fixed Quick launch; the
production relay uses Lumen's full existing router and needs its own TV check.
