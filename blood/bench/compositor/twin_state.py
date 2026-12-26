"""What the clients of twin-storm.py know after each step: the last word on everything
that has a last word, and what happens once in its order. Two compositors that say the
same in another number of words leave the same behind."""
import json, os


def _name(x): return getattr(x, 'label', x)


class Knows:
    """What one client was told. `now` stays from step to step, `once` is this step's."""

    def __init__(self, c): self.c, self.now, self.once, self.open, self.wheel, self.offers, self.handles, self.spaces, self.groups, self.dead = c, {}, [], {}, {}, {}, {}, {}, {}, set()

    def types(self, offer): return None if offer is None else sorted(self.offers.get(offer, []))

    def hear(self):
        for thing, name, v in self.c.got: self.event(thing, name, v)
        self.c.got.clear()

    def forget(self, label):
        """The client destroyed that: nobody is on it any more, and what was on its way to it is for nobody."""
        self.dead.add(label)
        for k, x in list(self.now.items()):
            if k.split(' ')[0] == label: del self.now[k]
            elif ' zwp_text_input_v3' in ' ' + k and x == label: self.now[k] = None
            elif k.endswith(' on') and isinstance(x, tuple): self.now[k] = tuple(y for y in x if y != label)
            elif x == label or isinstance(x, tuple) and x and x[0] == label: self.now[k] = None

    def event(self, t, name, v):
        n, i, l = self.now, t.iface, t.label
        if l in self.dead:
            if name == 'keymap' and v[1] is not None: os.close(v[1])
            return
        once = lambda *x: self.once.append((l, name, *x))
        if i == 'wl_pointer':
            if name == 'frame':
                self.open[l] = False
                if l in self.wheel: self.once.append((l, 'wheel', *self.wheel.pop(l)))
                return
            self.open[l] = t.version >= 5
            # One on its way to a surface that has just gone is for nothing.
            if name == 'enter': n[l] = (_name(v[1]), round(v[2], 2), round(v[3], 2)) if _name(v[1]) not in self.dead else None; self.c.entered = v[0]
            elif name == 'leave': n[l] = None
            elif name == 'motion': n[l] = (n[l][0], round(v[1], 2), round(v[2], 2)) if n.get(l) else None
            elif name == 'button': self.c.pressed = v[0]; self.c.serials.append(v[0]); once(v[2], v[3])
            else: self.wheel.setdefault(l, []).append((name, *(v if name.startswith(('axis_s', 'axis_d', 'axis_v', 'axis_r')) and name != 'axis_stop' else v[1:])))
        elif i == 'wl_keyboard':
            if name == 'enter': n[l] = (_name(v[1]), *sorted(v[2])) if v[1] is not None and v[1].id in self.c.things else None; self.c.serials.append(v[0])
            elif name == 'leave': n[l] = None
            elif name == 'modifiers': n[l + ' mods'] = tuple(v[1:])
            elif name == 'keymap' and v[1] is not None: os.close(v[1]); n[l + ' keymap'] = v[0]
            elif name == 'key': self.c.serials.append(v[0]); once(v[2], v[3])
            else: n[f'{l} {name}'] = tuple(v)
        elif i == 'xdg_surface': t.serial = v[0]; t.told = getattr(t, 'told', []) + [v[0]]
        elif i in ('xdg_toplevel', 'xdg_popup') and name.startswith('configure') or name == 'wm_capabilities': t.size = v[2:4] if i == 'xdg_popup' else v[:2] if name == 'configure' else getattr(t, 'size', None); n[f'{l} {name}'] = tuple(map(str, v))
        elif name == 'configure' and i in ('zwlr_layer_surface_v1', 'ext_session_lock_surface_v1'): t.serial = v[0]; t.told = getattr(t, 'told', []) + [v[0]]; t.size = v[1:3]; n[l + ' configure'] = tuple(v[1:])
        elif i == 'wl_surface' and name in ('enter', 'leave'):
            on = set(n.get(l + ' on', ())); (on.add if name == 'enter' else on.discard)(_name(v[0])); n[l + ' on'] = tuple(sorted(map(str, on)))
        elif i == 'wl_buffer': n[l + ' free'] = True
        elif i == 'wl_shm': n[f'{l} {v[0]}'] = True
        elif i in ('wl_output', 'zxdg_output_v1') and name == 'done': pass
        elif i in ('wl_output', 'zxdg_output_v1', 'wp_fractional_scale_v1', 'zxdg_toplevel_decoration_v1', 'wl_seat') or name.startswith('preferred'): n[f'{l} {name}'] = tuple(map(str, v))
        elif i in ('wl_data_offer', 'zwp_primary_selection_offer_v1'):
            if name == 'offer': self.offers.setdefault(t, []).append(v[0])
            else: n['drag ' + name] = v[0]
        elif i in ('wl_data_device', 'zwp_primary_selection_device_v1'):
            if name == 'data_offer': self.offers[v[0]] = []
            elif name == 'selection': t.offer = v[0]; n[l + ' selection'] = self.types(v[0])
            elif name == 'enter': t.drag = v[4]; t.drag_serial = v[0]; n[l + ' drag'] = (_name(v[1]), round(v[2], 2), round(v[3], 2), self.types(v[4]))
            elif name == 'motion' and n.get(l + ' drag'): n[l + ' drag'] = (n[l + ' drag'][0], round(v[1], 2), round(v[2], 2), n[l + ' drag'][3])
            elif name == 'leave': n[l + ' drag'] = None
            elif name == 'drop': t.dropped = getattr(t, 'drag', None); once()
        elif i in ('wl_data_source', 'zwp_primary_selection_source_v1') and name in ('target', 'action'): n[f'{l} {name}'] = v[0]
        elif i in ('ext_foreign_toplevel_list_v1', 'zwlr_foreign_toplevel_manager_v1') and name == 'toplevel':
            self.handles[v[0]] = l; v[0].label = f'{l} window{sum(1 for of in self.handles.values() if of == l)}'
        elif i in ('ext_foreign_toplevel_handle_v1', 'zwlr_foreign_toplevel_handle_v1'):
            if name in ('done', 'identifier'): return
            if name in ('output_enter', 'output_leave'):
                on = set(n.get(l + ' on', ())); (on.add if name == 'output_enter' else on.discard)(_name(v[0])); n[l + ' on'] = tuple(sorted(on))
            elif name == 'closed': self.forget_handle(t); once()
            else: n[f'{l} {name}'] = str(_name(v[0]))
        elif i == 'ext_workspace_manager_v1':
            if name == 'workspace': self.spaces[v[0]] = {}
            elif name == 'workspace_group': self.groups[v[0]] = {'outputs': set(), 'has': []}
            if name == 'done': self.tell_spaces(l)
        elif i == 'ext_workspace_group_handle_v1':
            g = self.groups[t]
            if name.startswith('output_'): (g['outputs'].add if name == 'output_enter' else g['outputs'].discard)(_name(v[0]))
            elif name == 'workspace_enter': g['has'].append(v[0])
            elif name == 'workspace_leave' and v[0] in g['has']: g['has'].remove(v[0])
            elif name == 'removed': del self.groups[t]
        elif i == 'ext_workspace_handle_v1':
            if name == 'removed': self.spaces.pop(t, None)
            elif name != 'id': self.spaces[t][name] = str(v[0])
        elif i == 'zwp_text_input_v3' and name in ('enter', 'leave'): self.c.came = name == 'enter'; n[l] = _name(v[0]) if name == 'enter' else None
        elif i == 'zwp_input_method_v2' and name != 'unavailable':
            if name in ('activate', 'deactivate'): n[l + ' active'] = name == 'activate'
            elif name == 'done': t.count = getattr(t, 'count', 0) + 1
            else: n[f'{l} {name}'] = str(v)
        elif i == 'zwp_input_method_keyboard_grab_v2':
            if name == 'key': once(v[2], v[3])
            else: n[f'{l} {name}'] = tuple(v[1:]) if name == 'modifiers' else True
            if name == 'keymap' and v[1] is not None: os.close(v[1])
        elif i in ('wp_presentation_feedback', 'xdg_activation_token_v1'):
            t.said = v; once()
        elif i == 'zwp_relative_pointer_v1': once(*(round(k, 2) for k in v[2:]))
        elif i in ('ext_data_control_device_v1', 'zwlr_data_control_device_v1'):
            if name == 'data_offer': self.offers[v[0]] = []
            else: n[f'{l} {name}'] = self.types(v[0]) if v else None
        elif i in ('ext_data_control_offer_v1', 'zwlr_data_control_offer_v1'): self.offers.setdefault(t, []).append(v[0])
        elif i == 'zwlr_output_power_v1': n[f'{l} {name}'] = tuple(map(str, v))
        elif name == 'popup_done': t.over = True; once()
        elif name == 'closed' and i == 'zwlr_layer_surface_v1': t.over = True; once()
        elif i == 'wl_display' and name == 'error': once(_name(v[0]), v[1])
        elif i == 'wl_registry': n[f'{l} {name} {v[1] if name == "global" else ""}'] = n.get(f'{l} {name} {v[1] if name == "global" else ""}', 0) + 1
        elif name == 'done' and i == 'zwp_text_input_v3': pass
        else: once(*(str(_name(x)) for x in v if i != 'wl_callback'))

    def forget_handle(self, t):
        for k in [k for k in self.now if k.startswith(t.label + ' ')]: del self.now[k]

    def tell_spaces(self, l):
        self.now[l] = sorted((sorted(map(str, g['outputs'])), [sorted(self.spaces.get(x, {}).items()) for x in g['has']]) for g in self.groups.values())

    def told(self):
        """All of it, and this step's is over."""
        for p, x in self.open.items(): self.now[p + ' without a frame'] = x
        if self.c.gone: self.now = {'gone': True}
        once = {}
        for l, *x in self.once: once.setdefault(l, []).append(tuple(x))
        self.once = []
        return {f'{self.c.name} {k}': x for k, x in self.now.items()} | {f'{self.c.name} {l}: this step': x for l, x in once.items()}


class Case:
    """One thing that differs: its key, what each says, all that each says, and the Room of Blood's side."""
    def __init__(self, *x):
        self.key, self.a, self.b, self.rust, self.blood, self.room = x
        self.name = (self.key.split(' ') + [''])[1]


def differences(rust, blood, wanted, room):
    """What is not the same, key by key; `wanted` are functions that name one if it is meant to be so."""
    out = []
    for k in sorted(rust.keys() | blood.keys()):
        a, b = rust.get(k, 'nothing'), blood.get(k, 'nothing')
        # Never told, and told that there is none, is one to a client.
        if a == b or {json.dumps(x, default=str) for x in (a, b)} <= {'"nothing"', 'null', '[]', 'false'}: continue
        out.append((k, a, b, next((w.__name__ for w in wanted if w(Case(k, a, b, rust, blood, room))), None)))
    return out
