# A screen reader's view of an app over AT-SPI, for the NixOS VM tests
# (nix/scootgreet-vm-test.nix and nix/scootlock-vm-test.nix): Python on
# libatspi through GObject introspection, as Orca reads it. `walk APP`
# prints the tree of the application named APP as JSON (`null` while it
# is not registered); `count APP` prints how many times the desktop
# lists it; `listen FILE` writes each focus, announcement, text
# change and window event as a JSON line.
{ pkgs }:

let
  python = pkgs.python3.withPackages (ps: [ ps.pygobject3 ]);
  script = pkgs.writeText "atspi-client.py" ''
    import json
    import sys

    import gi

    gi.require_version("Atspi", "2.0")
    from gi.repository import Atspi, GLib  # noqa: E402


    def described(acc):
        states = acc.get_state_set()
        return {
            "role": acc.get_role_name(),
            "name": acc.get_name() or "",
            "description": acc.get_description() or "",
            "focused": states.contains(Atspi.StateType.FOCUSED),
            "showing": states.contains(Atspi.StateType.SHOWING),
        }


    def apps(name):
        desktop = Atspi.get_desktop(0)
        found = []
        for i in range(desktop.get_child_count()):
            child = desktop.get_child_at_index(i)
            if child is not None and child.get_name() == name:
                found.append(child)
        return found


    def app(name):
        found = apps(name)
        return found[0] if found else None


    def walk(acc, depth, out):
        node = described(acc)
        node["depth"] = depth
        # A field's text, as a screen reader reads it: the password
        # field's only ever its mask characters.
        has_text = acc.get_text_iface() is not None
        node["text"] = Atspi.Text.get_text(acc, 0, -1) if has_text else None
        out.append(node)
        for i in range(acc.get_child_count()):
            child = acc.get_child_at_index(i)
            if child is not None:
                walk(child, depth + 1, out)


    def listen(path):
        out = open(path, "a", buffering=1)

        def heard(event):
            record = {"type": event.type, "detail1": event.detail1}
            try:
                record.update(described(event.source))
            except GLib.Error as error:
                record["error"] = str(error)
            if isinstance(event.any_data, str):
                record["data"] = event.any_data
            out.write(json.dumps(record) + "\n")

        listener = Atspi.EventListener.new(heard)
        for kind in (
            "object:state-changed:focused",
            "object:announcement",
            "object:text-changed",
            "window:activate",
        ):
            listener.register(kind)
        out.write(json.dumps({"type": "listening"}) + "\n")
        Atspi.event_main()


    if sys.argv[1] == "count":
        # How many times the desktop lists the app: once.
        print(len(apps(sys.argv[2])))
    elif sys.argv[1] == "walk":
        found = app(sys.argv[2])
        if found is None:
            print("null")
            sys.exit(0)
        nodes = []
        walk(found, 0, nodes)
        print(json.dumps(nodes))
    else:
        listen(sys.argv[2])
  '';
in
pkgs.writeShellScript "atspi-client" ''
  export GI_TYPELIB_PATH=${pkgs.at-spi2-core}/lib/girepository-1.0:${pkgs.glib.out}/lib/girepository-1.0:${pkgs.gobject-introspection}/lib/girepository-1.0
  exec ${python}/bin/python3 ${script} "$@"
''
