// TOML for the gates, read by Python's own parser, so they need no package.
import { spawnSync } from 'node:child_process';

const READ = 'import sys, json, tomllib; print(json.dumps(tomllib.loads(sys.stdin.read()), default=str))';

// The document as an object; throws with the parser's words when it is none.
export function parse(text) {
  const { status, stdout, stderr, error } = spawnSync('python3', ['-c', READ], { input: text, encoding: 'utf8' });
  if (error) throw error;
  if (status !== 0) throw new Error(stderr.trim().split('\n').pop());
  return JSON.parse(stdout);
}
