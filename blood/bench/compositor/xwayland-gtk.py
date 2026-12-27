#!/usr/bin/env python3
"""A window to drag from and to drop on, for xwayland-picks.sh: its left half
gives TEXT, its right half writes down what it gets. GDK_BACKEND says whether
it is an X11 or a Wayland client. It needs PyGObject and GTK 3.
  xwayland-gtk.py NAME TEXT LOG [move]"""
import sys
import gi
gi.require_version('Gtk', '3.0')
from gi.repository import Gdk, Gtk
name, text, log = sys.argv[1:4]
actions = Gdk.DragAction.MOVE if 'move' in sys.argv else Gdk.DragAction.COPY
out = open(log, 'a', buffering=1)
def say(*w): out.write(name + ' ' + ' '.join(str(x) for x in w) + '\n')
Gtk.Window.set_default_icon_name('x')
w = Gtk.Window(title=name); w.set_wmclass(name, name)
row = Gtk.Box(homogeneous=True); w.add(row)
a, b = Gtk.EventBox(), Gtk.EventBox()
for box in (a, b): row.add(box)
a.drag_source_set(Gdk.ModifierType.BUTTON1_MASK, [], actions); a.drag_source_add_text_targets()
b.drag_dest_set(Gtk.DestDefaults.ALL, [], Gdk.DragAction.COPY | Gdk.DragAction.MOVE); b.drag_dest_add_text_targets()
a.connect('drag-begin', lambda *_: say('begins'))
a.connect('drag-data-get', lambda _w, _c, data, *_: data.set_text(text, -1))
a.connect('drag-end', lambda _w, c: say('ends', c.get_selected_action().value_nicks))
a.connect('drag-failed', lambda *_: say('failed'))
b.connect('drag-data-received', lambda _w, c, x, y, data, *_: say('got', repr(data.get_text())[:60], len(data.get_text() or ''), c.get_selected_action().value_nicks))
w.connect('destroy', Gtk.main_quit)
w.show_all(); say('ready')
Gtk.main()
