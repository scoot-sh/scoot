#!/usr/bin/env python3
"""Tests for scripts/promo-site-assets.sh, which turns a promo set's tour
into the docs site's homepage tour and the README's poster, and for the
assets committed from it.
Run: python3 scripts/test_promo_site_assets.py

Each script case builds a throwaway repo (git, the two caption files) and a
tiny promo set made with ffmpeg, so it runs in seconds. Without ffmpeg the
cases skip, unless PROMO_TESTS_NEED_FFMPEG=1 (CI) makes that a failure.
"""

import hashlib
import json
import os
import re
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent
SCRIPT = SCRIPTS / "promo-site-assets.sh"
REPO = SCRIPTS.parent
NEED_FFMPEG = os.environ.get("PROMO_TESTS_NEED_FFMPEG") == "1"
HAVE_FFMPEG = bool(shutil.which("ffmpeg") and shutil.which("ffprobe"))
MD_LINK = re.compile(r"\[`([0-9a-f]{8})`\]\(https://github\.com/scoot-sh/scoot/commit/([0-9a-f]{40})\)")
HTML_LINK = re.compile(r'<a href="https://github\.com/scoot-sh/scoot/commit/([0-9a-f]{40})"><code>([0-9a-f]{8})</code></a>')
OLD_SHA = "0123456789abcdef0123456789abcdef01234567"
CAPTION = f"*Recorded on scoot [`{OLD_SHA[:8]}`](https://github.com/scoot-sh/scoot/commit/{OLD_SHA}).*\n"
HTML_CAPTION = (
    f'html: \'<figcaption>Recorded on scoot <a href="https://github.com/scoot-sh/scoot/commit/{OLD_SHA}">'
    f"<code>{OLD_SHA[:8]}</code></a>.</figcaption>'\n"
)
SITE_TOUR = ("tour.webm", "tour.mp4", "tour-poster.webp", "tour.json")


def commit_links(text):
    """(short, full) for every caption commit link, Markdown or HTML."""
    return MD_LINK.findall(text) + [(short, full) for full, short in HTML_LINK.findall(text)]


def need_ffmpeg(test):
    if HAVE_FFMPEG or NEED_FFMPEG:
        return test
    return unittest.skip("ffmpeg/ffprobe not installed")(test)


def probe(path):
    out = subprocess.run(
        ["ffprobe", "-v", "error", "-show_streams", "-show_format", "-of", "json", str(path)],
        capture_output=True, text=True, check=True,
    ).stdout
    return json.loads(out)


def tree_digest(root):
    digest = hashlib.sha256()
    for path in sorted(p for p in root.rglob("*") if p.is_file() and ".git" not in p.parts):
        digest.update(str(path.relative_to(root)).encode())
        digest.update(path.read_bytes())
    return digest.hexdigest()


def git(repo, *args):
    return subprocess.run(
        ["git", "-C", str(repo), *args], capture_output=True, text=True, check=True,
        env={**os.environ, "GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@t",
             "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@t"},
    ).stdout.strip()


@need_ffmpeg
class PromoSiteAssets(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        # One small 1 s source with an audio track, shared by every case
        # (copied into each set): the audio strip is proven, not assumed,
        # and the 1280x720 output proves the scale. Small, so VP9 is quick.
        cls.cache = Path(tempfile.mkdtemp())
        cls.source = cls.cache / "tour.mp4"
        subprocess.run(
            ["ffmpeg", "-v", "error", "-y",
             "-f", "lavfi", "-i", "testsrc=size=320x180:rate=10:duration=1",
             "-f", "lavfi", "-i", "sine=frequency=440:duration=1",
             "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p",
             "-c:a", "aac", "-shortest", str(cls.source)],
            check=True,
        )

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.cache)

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.repo = self.tmp / "repo"
        (self.repo / "site/src/content/docs").mkdir(parents=True)
        (self.repo / "docs/assets").mkdir(parents=True)
        (self.repo / "site/public").mkdir(parents=True)
        self.index = self.repo / "site/src/content/docs/index.md"
        self.readme = self.repo / "README.md"
        self.index.write_text("---\nhero:\n  " + HTML_CAPTION + "---\n")
        self.readme.write_text("# scoot\n\n" + CAPTION)
        git(self.repo, "init", "-q")
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "base")
        self.commit = git(self.repo, "rev-parse", "HEAD")
        self.set = self.tmp / "set"
        (self.set / "clips").mkdir(parents=True)
        shutil.copy(self.source, self.set / "clips/tour.mp4")
        self.write_run()

    def tearDown(self):
        shutil.rmtree(self.tmp)

    def write_run(self, **overrides):
        run = {
            "look": "afterglow", "look_source": "shipped",
            "commit": "70b54f617791f000e7e6d061a812eabc436ba407", "commit_pinned": True,
            "checkout_had_uncommitted_changes": False, "mode": "all",
            "binaries": "release", "clip_size": "1080p",
        }
        run.update(overrides)
        run = {k: v for k, v in run.items() if v is not None}
        (self.set / "run.json").write_text(json.dumps(run))

    def good_args(self, commit=None):
        return ("--built-from", commit or self.commit, "--poster-at", "0.5", str(self.set))

    def run_script(self, *args, **env):
        full_env = {**os.environ, "PROMO_SITE_REPO": str(self.repo)}
        full_env.update(env)
        return subprocess.run(
            ["bash", str(SCRIPT), *args], env=full_env, capture_output=True, text=True, timeout=300,
        )

    def assert_refused(self, needle, *args, **env):
        before = tree_digest(self.repo)
        result = self.run_script(*args, **env)
        self.assertNotEqual(result.returncode, 0, result.stdout)
        self.assertIn(needle, result.stderr)
        self.assertEqual(tree_digest(self.repo), before, "a refused run must write nothing")

    # --- A good set ---

    def test_a_good_set_writes_a_silent_1280_wide_webm_and_mp4_with_a_poster(self):
        result = self.run_script(*self.good_args())
        self.assertEqual(result.returncode, 0, result.stderr)
        tour = self.repo / "site/public/tour"
        for name in SITE_TOUR:
            self.assertTrue((tour / name).is_file(), name)
        webm, mp4 = probe(tour / "tour.webm"), probe(tour / "tour.mp4")
        for info, codec in ((webm, "vp9"), (mp4, "h264")):
            kinds = [s["codec_type"] for s in info["streams"]]
            self.assertEqual(kinds, ["video"], "no audio track, only video")
            self.assertEqual(info["streams"][0]["codec_name"], codec)
            self.assertEqual((info["streams"][0]["width"], info["streams"][0]["height"]), (1280, 720))
        # faststart: the MP4's index comes before its data, so it plays
        # while it downloads.
        head = (tour / "tour.mp4").read_bytes()
        self.assertLess(head.find(b"moov"), head.find(b"mdat"))
        poster = probe(tour / "tour-poster.webp")["streams"][0]
        self.assertEqual((poster["codec_name"], poster["width"], poster["height"]), ("webp", 1280, 720))
        readme_poster = probe(self.repo / "docs/assets/tour-poster.webp")["streams"][0]
        self.assertEqual((readme_poster["codec_name"], readme_poster["width"]), ("webp", 1280))

    def test_a_good_set_records_the_commit_in_the_manifest_and_both_captions(self):
        result = self.run_script(*self.good_args(self.commit[:10]))
        self.assertEqual(result.returncode, 0, result.stderr)
        manifest = json.loads((self.repo / "site/public/tour/tour.json").read_text())
        self.assertEqual(manifest["built_from"], self.commit)
        self.assertEqual(manifest["shown_commit"], "70b54f617791f000e7e6d061a812eabc436ba407")
        self.assertEqual(manifest["look"], "afterglow")
        self.assertEqual(manifest["binaries"], "release")
        for path in (self.index, self.readme):
            links = commit_links(path.read_text())
            self.assertEqual(links, [(self.commit[:8], self.commit)], path.name)
            self.assertNotIn(OLD_SHA, path.read_text())

    def test_running_it_twice_gives_the_same_captions(self):
        self.assertEqual(self.run_script(*self.good_args()).returncode, 0)
        first = (self.index.read_text(), self.readme.read_text())
        self.assertEqual(self.run_script(*self.good_args()).returncode, 0)
        self.assertEqual((self.index.read_text(), self.readme.read_text()), first)

    # --- Refusals: each writes nothing ---

    def test_a_set_without_a_tour_is_refused(self):
        (self.set / "clips/tour.mp4").unlink()
        self.assert_refused("no clips/tour.mp4", "--built-from", self.commit, str(self.set))

    def test_a_set_without_run_json_is_refused(self):
        (self.set / "run.json").unlink()
        self.assert_refused("no run.json", "--built-from", self.commit, str(self.set))

    def test_a_set_from_debug_binaries_is_refused(self):
        self.write_run(binaries="debug")
        self.assert_refused("release binaries", "--built-from", self.commit, str(self.set))

    def test_a_stitched_set_without_provenance_is_refused(self):
        (self.set / "run.json").write_text(json.dumps({"mode": "stitch", "clips": []}))
        self.assert_refused("release binaries", "--built-from", self.commit, str(self.set))

    def test_a_run_json_that_is_not_json_is_refused_as_not_json(self):
        (self.set / "run.json").write_text('{"binaries": "release",')
        self.assert_refused("is not JSON", "--built-from", self.commit, str(self.set))
        result = self.run_script("--built-from", self.commit, str(self.set))
        self.assertNotIn("release binaries", result.stderr)

    def test_a_run_json_that_is_not_an_object_is_refused_as_not_an_object(self):
        good = json.dumps({"look": "afterglow", "commit_pinned": True,
                           "checkout_had_uncommitted_changes": False, "binaries": "release"})
        for text in ("[]", "null", '"release"', "", f"[] {good}", f"{good}\n{good}"):
            with self.subTest(run_json=text):
                (self.set / "run.json").write_text(text)
                self.assert_refused("not one JSON object", "--built-from", self.commit, str(self.set))
                result = self.run_script("--built-from", self.commit, str(self.set))
                self.assertNotIn("release binaries", result.stderr)

    def test_a_set_whose_shown_commit_was_not_pinned_is_refused(self):
        self.write_run(commit_pinned=False)
        self.assert_refused("PROMO_COMMIT", "--built-from", self.commit, str(self.set))

    def test_a_set_from_a_dirty_checkout_is_refused(self):
        self.write_run(checkout_had_uncommitted_changes=True)
        self.assert_refused("uncommitted changes", "--built-from", self.commit, str(self.set))

    def test_a_set_in_another_look_is_refused(self):
        self.write_run(look="linen")
        self.assert_refused("afterglow", "--built-from", self.commit, str(self.set))

    def test_a_missing_built_from_is_refused_with_the_usage(self):
        self.assert_refused("usage", str(self.set))

    def test_a_built_from_that_is_no_commit_here_is_refused(self):
        self.assert_refused("not a commit", "--built-from", "deadbeefdeadbeef", str(self.set))

    def test_a_built_from_off_origin_main_is_refused(self):
        git(self.repo, "update-ref", "refs/remotes/origin/main", self.commit)
        git(self.repo, "commit", "-q", "--allow-empty", "-m", "a side commit")
        side = git(self.repo, "rev-parse", "HEAD")
        self.assert_refused("not on origin/main", "--built-from", side, str(self.set))

    def test_a_built_from_on_origin_main_is_accepted(self):
        git(self.repo, "update-ref", "refs/remotes/origin/main", self.commit)
        result = self.run_script(*self.good_args())
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse((self.repo / ".promo-site-assets.stage").exists(), "the stage is cleaned up")

    def test_a_caption_without_the_commit_link_is_refused(self):
        self.readme.write_text("# scoot\n\nno caption here\n")
        self.assert_refused("README.md", "--built-from", self.commit, str(self.set))

    def test_a_poster_time_past_the_end_is_refused(self):
        self.assert_refused("no frame at 9s", "--built-from", self.commit, "--poster-at", "9", str(self.set))

    def test_a_video_over_budget_is_refused(self):
        self.assert_refused(
            "over its budget", *self.good_args(),
            PROMO_SITE_MAX_VIDEO_BYTES="1000",
        )


class CommittedTour(unittest.TestCase):
    """The assets committed from the script: what the site and README show."""

    def test_the_captions_name_the_commit_the_manifest_records(self):
        manifest = json.loads((REPO / "site/public/tour/tour.json").read_text())
        sha = manifest["built_from"]
        for path in (REPO / "README.md", REPO / "site/src/content/docs/index.md"):
            self.assertIn((sha[:8], sha), commit_links(path.read_text()), path.name)

    def test_the_readme_poster_links_to_the_tour_with_the_wallpaper_credit_beside_it(self):
        text = (REPO / "README.md").read_text()
        match = re.search(
            r"\[!\[[^\]]+\]\(docs/assets/tour-poster\.webp\)\]\((https://www\.scoot\.sh/[^)]*)\)\n\n(\*[^\n]+\*)",
            text,
        )
        self.assertIsNotNone(match, "README: a poster image that links to the site, then a caption")
        self.assertTrue((REPO / "docs/assets/tour-poster.webp").is_file())
        caption = match.group(2)
        for needle in ("ESO/M. Kornmesser", "CC BY 4.0", "github.com/scoot-sh/scoot/commit/"):
            self.assertIn(needle, caption)
        self.assertLessEqual((REPO / "docs/assets/tour-poster.webp").stat().st_size, 250_000)

    @need_ffmpeg
    def test_the_committed_videos_are_silent_and_1280_wide(self):
        for name in ("tour.webm", "tour.mp4"):
            info = probe(REPO / "site/public/tour" / name)
            self.assertEqual([s["codec_type"] for s in info["streams"]], ["video"], name)
            self.assertEqual(info["streams"][0]["width"], 1280, name)


class StageDir(unittest.TestCase):
    """The script stages its output in the repo root; a killed run must not
    leave something `git add -A` would commit."""

    def test_the_stage_dir_is_gitignored(self):
        result = subprocess.run(
            ["git", "-C", str(REPO), "check-ignore", "-q", ".promo-site-assets.stage/tour.mp4"],
            capture_output=True,
        )
        self.assertEqual(result.returncode, 0, ".promo-site-assets.stage/ must be in .gitignore")


if __name__ == "__main__":
    unittest.main()
