# Keyboard layouts

`*.xkb` are the layouts of xkeyboard-config (MIT licence, see
https://gitlab.freedesktop.org/xkeyboard-config/xkeyboard-config/-/blob/master/COPYING)
as compiled by libxkbcommon for the evdev rules and a pc105 keyboard. SysBoard
reads them for itself and hands them to the programs that speak Wayland.
`names.txt`: key symbols and the characters they stand for.
`compose.txt`: what a dead key makes of the letter after it (from Unicode).
