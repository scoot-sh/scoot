// A Vitest environment for tests that mount a Vue SFC through a custom
// renderer: still Node and no DOM, as every lab test, but Vite transforms
// the test's modules for the client, so each SFC carries its client render
// function (in the default `node` environment it is compiled for SSR only,
// and a mounted component draws nothing). A test opts in with the docblock
// `// @vitest-environment vue-client`; vite.config.ts maps the name here.
export default { name: "vue-client", viteEnvironment: "client", setup: () => ({ teardown() {} }) }
