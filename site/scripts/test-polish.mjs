// The rules of scripts/polish.mjs, on small pieces of HTML.
import assert from 'node:assert/strict';
import { highlight, linkHeadings, typeset } from './polish.mjs';

const plain = (html) => html.replace(/<[^>]*>/g, '');
const nix = (code) => highlight(`<code class="language-nix">${code}</code>`).html;

const code = "{ pkgs, ... }: {\n  # it's a comment\n  a.b = &quot;x # y&quot;;\n  c = ''\n    if true\n  '';\n  inherit (pkgs) input-method;\n  d = true;\n}\n";
assert.equal(plain(nix(code)), code, 'coloring changes no character');
assert.match(nix(code), /<span class="tok tok-comment"># it's a comment<\/span>/);
assert.match(nix(code), /<span class="tok tok-property">a\.b<\/span>/);
assert.match(nix(code), /<span class="tok tok-string">&quot;x # y&quot;<\/span>/);
assert.match(nix(code), /<span class="tok tok-string">''\n    if true\n  ''<\/span>/);
assert.match(nix(code), /<span class="tok tok-keyword">inherit<\/span>/);
assert.match(nix(code), / input-method</, 'a keyword inside a word stays plain');

const heading = linkHeadings('<h2 id="a-b">A <code>b</code></h2>').html;
assert.equal(heading, '<h2 id="a-b">A <code>b</code><a class="heading-link" href="#a-b" aria-label="Link to A b"></a></h2>');

const said = (html) => typeset(`<body>${html}`).slice(6);
assert.equal(said('<p>&quot;it&#39;s&quot; (&quot;<code>--a &quot;b&quot;</code>&quot;)...</p>'), '<p>“it’s” (“<code>--a &quot;b&quot;</code>”)…</p>');
assert.equal(said("<p>the apps' <em>'x'</em> a -- b</p>"), '<p>the apps’ <em>‘x’</em> a – b</p>');
assert.equal(said("<p>'<code>/a/</code>'. b</p>"), '<p>‘<code>/a/</code>’. b</p>');
console.log('test-polish: ok');
