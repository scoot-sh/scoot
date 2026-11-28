<script setup lang="ts">
// Helix in foot, highlighted from the terminal palette the way the look's
// apps/helix.toml template maps it (keywords red, functions blue, strings
// green, types cyan, comments dim).
import { useFoot } from "./foot"

defineProps<{ kind: string; focused: boolean; w: number; h: number; title: string }>()
const foot = useFoot()

type Tok = [string, string?]
const K = "var(--c1)"
const F = "var(--c4)"
const S = "var(--c2)"
const T = "var(--c6)"
const C = "var(--dim)"
const M = "var(--c5)"
const N = "var(--c3)"
const LINES: Tok[][] = [
  [["//! The bar's entry point: parse the command line, load the config, run.", C]],
  [],
  [["use ", K], ["scootui", T], ["::{"], ["Theme", T], [", "], ["Timing", T], ["};"]],
  [["use ", K], ["std", T], ["::"], ["process", T], ["::"], ["ExitCode", T], [";"]],
  [],
  [["/// How long a popup waits before it opens on hover.", C]],
  [["const ", K], ["TOOLTIP_DELAY_MS", N], [": "], ["u32", T], [" = "], ["500", N], [";"]],
  [],
  [["fn ", K], ["main", F], ["() -> "], ["ExitCode", T], [" {"]],
  [["    let ", K], ["command"], [" = "], ["match ", K], ["cli", T], ["::"], ["parse", F], ["(std::env::args_os()) {"]],
  [["        Ok", T], ["(command) => command,"]],
  [["        Err", T], ["(error) => {"]],
  [["            warn!", M], ["("], ['"scootbar: {error}"', S], [");"]],
  [["            return ", K], ["ExitCode", T], ["::"], ["from", F], ["("], ["USAGE_ERROR", N], [");"]],
  [["        }"]],
  [["    };"]],
  [["    match ", K], ["command {"]],
  [["        Command", T], ["::"], ["Daemon", T], ["(args) => "], ["run_daemon", F], ["(args),"]],
  [["        Command", T], ["::"], ["Msg", T], ["(msg) => "], ["run_msg", F], ["(msg),"]],
  [["        Command", T], ["::"], ["Version", T], [" => "], ["print_out", F], ["("], ["env!", M], ["("], ['"CARGO_PKG_VERSION"', S], [")),"]],
  [["    }"]],
  [["}"]],
  [],
  [["/// `daemon`: the config file, then the flags over it.", C]],
  [["fn ", K], ["run_daemon", F], ["(args: "], ["DaemonArgs", T], [") -> "], ["ExitCode", T], [" {"]],
  [["    let ", K], ["theme"], [" = "], ["Theme", T], ["::"], ["from_look", F], ["(&args.look);"]],
  [["    let ", K], ["timing"], [" = "], ["Timing", T], ["::"], ["new", F], ["(args.curve, "], ["250", N], [", "], ["1.0", N], [");"]],
  [["    if let ", K], ["Err", T], ["(error) = "], ["daemon", T], ["::"], ["run", F], ["(theme, timing) {"]],
  [["        warn!", M], ["("], ['"scootbar: {error}"', S], [");"]],
  [["        return ", K], ["ExitCode", T], ["::"], ["FAILURE", N], [";"]],
  [["    }"]],
  [["    ExitCode", T], ["::"], ["SUCCESS", N]],
  [["}"]],
  [],
  [["#[cfg(test)]", M]],
  [["mod ", K], ["tests", T], [";"]],
]
const START = 71
</script>

<template>
  <div class="hx" :style="foot.style">
    <div class="code">
      <div v-for="(line, i) in LINES" :key="i" class="ln" :class="{ cur: i === 8 }">
        <span class="no">{{ START + i }}</span>
        <span class="src"><span v-for="(tok, j) in line" :key="j" :style="tok[1] ? { color: tok[1] } : undefined">{{ tok[0] }}</span><span v-if="i === 8 && focused" class="caret" /></span>
      </div>
    </div>
    <div class="status">
      <span class="mode">NOR</span>
      <span>crates/scootbar/src/main.rs</span>
      <span class="sp" />
      <span>79:1</span>
      <span>rust</span>
    </div>
    <div class="msg">Loaded 1 file.</div>
  </div>
</template>

<style scoped>
.hx {
  position: absolute;
  inset: 0;
  overflow: hidden;
  white-space: pre;
  display: flex;
  flex-direction: column;
}
.code {
  flex: 1;
  min-height: 0;
  overflow: hidden;
}
.ln {
  display: flex;
}
.ln.cur {
  background: color-mix(in srgb, var(--fg) 6%, transparent);
}
.no {
  width: 3.2em;
  text-align: right;
  padding-right: 1.2em;
  color: color-mix(in srgb, var(--dim) 70%, transparent);
  flex: none;
}
.cur .no {
  color: var(--fg);
}
.caret {
  display: inline-block;
  width: 0.6em;
  height: 1.15em;
  vertical-align: text-bottom;
  background: var(--fg);
  opacity: 0.85;
}
.status {
  display: flex;
  gap: 1.2em;
  padding: 0.1em 0.6em 0.1em 0;
  background: color-mix(in srgb, var(--fg) 8%, transparent);
}
.mode {
  padding: 0 0.6em;
  background: var(--accent);
  color: var(--accent-fg);
  font-weight: 700;
}
.sp {
  flex: 1;
}
.msg {
  padding-top: 0.1em;
}
</style>
