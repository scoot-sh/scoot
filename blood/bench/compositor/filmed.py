"""filmed.py: a headless scoot of its own and a client that films it, for look-shown.py and first-shown.py: arm() waits until
nothing new comes and asks for the next picture, came() waits for that one,
seems() for the first that looks another way, spent() is scoot's processor time in ns."""
import importlib.util, mmap, os, sys, time
HERE = os.path.dirname(os.path.abspath(__file__))
def beside(name):
    kept, sys.argv = sys.argv, ["x", "x"]
    try: spec = importlib.util.spec_from_file_location("talk", HERE + "/" + name); it = importlib.util.module_from_spec(spec); spec.loader.exec_module(it); return it
    finally: sys.argv = kept
talk = beside("compositor-talk.py")


class One:
    def __init__(self, program, host=None):
        # In a window of another scoot's, if one is named.
        self.host = host and talk.World(host, size=(1280, 720))
        self.w = w = talk.World(program, '[appearance]\nbackground_color = "#102030"\n', size=(1280, 720), inside=self.host); self.c = c = w.client("films"); out = c.bind("wl_output")
        shm = c.bind("wl_shm"); source = c.bind("ext_output_image_capture_source_manager_v1").create_source(out)
        self.session = c.bind("ext_image_copy_capture_manager_v1").create_session(source, 0); c.sync()
        self.size = (W, H) = c.last["ext_image_copy_capture_session_v1", "buffer_size"]; form = c.last["ext_image_copy_capture_session_v1", "shm_format"][0]
        fd = os.memfd_create("film"); os.ftruncate(fd, W * H * 4); self.buffer = shm.create_pool(fd, W * H * 4).create_buffer(0, W, H, W * 4, form); self.seen = mmap.mmap(fd, W * H * 4); self.frame = None
    def film(self):
        if self.frame: self.frame.destroy()
        self.frame = f = self.session.create_frame(); f.attach_buffer(self.buffer); f.damage_buffer(0, 0, *self.size); f.capture()
    def came(self, within):
        end = time.time() + within
        while time.time() < end:
            for who, what, value in self.c.got:
                if who is self.frame and what == "failed": sys.exit("no picture: %s" % value)
                if who is self.frame and what == "ready": return True
            self.c.got.clear(); self.c.hear(within / 3)
        return False
    def arm(self):
        # What was drawn since the last picture comes at once; the one that is asked for after it waits for something new.
        for _ in range(20):
            self.film(); self.c.got.clear()
            if not self.came(.06): self.was, self.same = self.seen[:], 0; return
        sys.exit("it draws all the time")
    def seems(self, within):
        """When the output looked another way than at `arm` (perf_counter), or None. Some scoots answer with the same picture
        when a client commits nothing new: that is none."""
        was, end = self.was, time.time() + within
        while time.time() < end and self.came(within):
            at = time.perf_counter()
            if self.seen[:] != was: return at
            self.film(); self.c.got.clear(); self.same += 1
    def end(self):
        self.w.end()
        if self.host: self.host.end()
    def spent(self): p = "/proc/%d/task" % self.w.proc.pid; return sum(int(open("%s/%s/schedstat" % (p, t)).read().split()[0]) for t in os.listdir(p))
