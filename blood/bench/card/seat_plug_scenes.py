"""More of compositor_plug_scenes.py, for what only connectors can do: the first
or the last screen goes, another comes in its place, a screen has another size,
and what the config says of one that comes later. For seat-talk.py."""
import time
from compositor_scenes import _known_lock
from compositor_plug_scenes import _all, _bars, _comes, _goes, _hung, _known_plugs, _lock, _program, _window


def plug_first(w):
    """The first screen goes and comes back while the second stays."""
    _known_plugs(w)
    a = _program(w, 'a'); _bars(w); _window(w, a, 'one'); _comes(w); w.act('focus-output-right'); _window(w, a, 'two'); _all(w, 'two screens')
    _goes(w, 'eDP-1'); _all(w, 'the first is gone')
    _window(w, a, 'three'); _all(w, 'a window meanwhile')
    _comes(w, 'eDP-1'); _all(w, 'the first is back')
    _comes(w, 'HDMI-A-1'); _all(w, 'a third'); _goes(w, 'DP-1'); _all(w, 'without the middle one'); _comes(w, 'DP-1', '1600x900*'); _all(w, 'the middle one is larger')


def plug_last(w):
    """The only screen goes; it comes back, and then another."""
    _known_plugs(w)
    a = _program(w, 'a'); _bars(w); _window(w, a, 'one'); s = _window(w, a, 'two'); _all(w, 'one screen')
    _goes(w, 'eDP-1'); _all(w, 'none'); _window(w, a, 'three'); _all(w, 'a window meanwhile'); _comes(w, 'eDP-1'); _all(w, 'back')
    _hung(w, a, s); s.top.set_fullscreen(None); _all(w, 'fullscreen')
    _goes(w, 'eDP-1'); time.sleep(0.2); _comes(w, 'DP-1'); _all(w, 'another in its place'); _comes(w, 'eDP-1'); _all(w, 'both')


def plug_sizes(w):
    """A screen changes its size, and scoot its scale, under windows, a popup and one that covers all."""
    _known_plugs(w)
    a = _program(w, 'a'); _bars(w); _window(w, a, 'one'); s = _window(w, a, 'two'); _hung(w, a, s); _all(w, 'as it was')
    def through(what):
        for size in ('1600x900*', '800x600*', '641x481*'): w.machine.remodel('eDP-1', size); time.sleep(0.2); _all(w, what + ' ' + size)
        for scale in (1.5, 2, 1.25, 1): w.note('scale', w.ask(type='output_scale', output=w.ask(type='outputs')['outputs'][0]['id'], scale=scale)); _all(w, f'{what} at {scale}')
        w.machine.remodel('eDP-1', '1366x768*'); time.sleep(0.2); _all(w, what + ' as before')
    through('windows'); s.top.set_fullscreen(None); _all(w, 'fullscreen'); through('fullscreen')


def plug_locked_sizes(w):
    """The same behind a lock, and the only screen goes and comes back."""
    _known_plugs(w); _known_lock(w)
    w.known(r'^locker: wl_keyboard1.leave\(#, wl_surface1\)', 'a surface that the locker destroyed in the same breath is not told of any more')
    a = _program(w, 'a'); _window(w, a, 'one'); c = _lock(w); _all(w, 'locked')
    w.machine.remodel('eDP-1', '1600x900*'); time.sleep(0.2); _all(w, 'larger')
    w.note('scale', w.ask(type='output_scale', output=w.ask(type='outputs')['outputs'][0]['id'], scale=1.5)); _all(w, 'at 1.5')
    _goes(w, 'eDP-1'); w.note('locked', w.ask(type='locked')); _all(w, 'no screen'); w.key('a'); _comes(w, 'DP-1'); w.note('locked', w.ask(type='locked')); _all(w, 'another'); w.key('b'); _all(w, 'typed')
    c.lock.unlock_and_destroy(); [c.left(n) for n in list(c.panes)]; c.met = lambda n: None; _all(w, 'open')


def plug_configured(w):
    """The config has a scale, a mode and a place for screens that come later."""
    _known_plugs(w)
    w.known(r'^bar: wl_surface\d+.preferred_buffer_scale', 'the bar of a screen that goes is told the scale of what is left')
    a = _program(w, 'a'); _bars(w); _window(w, a, 'one'); _all(w, 'one screen')
    _comes(w); _all(w, 'the one at 1.5 on the left'); _comes(w, 'HDMI-A-1'); _all(w, 'the one with a mode'); w.act('focus-output-left'); _window(w, a, 'two'); _all(w, 'a window')
    w.note('scale', w.ask(type='output_scale', output=2, scale=2)); _all(w, 'another scale by hand'); _goes(w); _all(w, 'it goes'); _comes(w); _all(w, 'and is back')
plug_configured.config = '[[outputs]]\nname = "DP-1"\nscale = 1.5\nposition = [-854, 0]\n[[outputs]]\nname = "HDMI-A-1"\nmode = "800x600"\n'
