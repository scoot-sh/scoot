// The rules of scripts/polish.mjs, on small pieces of HTML.
import assert from 'node:assert/strict';
import { highlight, linkHeadings, typeset } from './polish.mjs';

const ini = (code) => highlight(`<code class="language-ini">${code}</code>`).html;

const code = '# a = b\n[Unit]\nExecStart=/bin/a --b=c\n';
assert.equal(ini(code).replace(/<[^>]*>/g, ''), code, 'coloring changes no character');
assert.match(ini(code), /<span class="tok tok-comment"># a = b<\/span>/);
assert.match(ini(code), /<span class="tok tok-property">ExecStart<\/span><span class="tok tok-operator">=<\/span>\/bin/);

const heading = linkHeadings('<h2 id="a-b">A <code>b</code></h2>').html;
assert.equal(heading, '<h2 id="a-b">A <code>b</code><a class="heading-link" href="#a-b" aria-label="Link to A b"></a></h2>');

const said = (html) => typeset(`<body>${html}`).slice(6);
assert.equal(said('<p>&quot;it&#39;s&quot; (&quot;<code>--a &quot;b&quot;</code>&quot;)...</p>'), '<p>“it’s” (“<code>--a &quot;b&quot;</code>”)…</p>');
assert.equal(said("<p>the apps' <em>'x'</em> a -- b</p>"), '<p>the apps’ <em>‘x’</em> a – b</p>');
assert.equal(said("<p>'<code>/a/</code>'. b</p>"), '<p>‘<code>/a/</code>’. b</p>');
console.log('test-polish: ok');
