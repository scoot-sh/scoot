import "@fontsource/noto-sans-mono/400.css"
import "@fontsource/noto-sans-mono/700.css"
import "@fontsource/fira-code/400.css"
import "@fontsource/fira-code/700.css"
// Faces the lab-only looks name (all OFL): Inter for UI (300 for the auth
// kit's clock), JetBrains Mono and
// IBM Plex Mono for terminals, IBM Plex Sans, Fraunces for display clocks.
// Latin subsets only, to keep the bundle small.
// 300: the greeter's and the lock's clocks on dark looks (ux-brief §1.2; their time draws in the variable Inter below).
import "@fontsource/inter/latin-300.css"
import "@fontsource/inter/latin-400.css"
import "@fontsource/inter/latin-500.css"
import "@fontsource/inter/latin-600.css"
import "@fontsource/inter/latin-700.css"
import "@fontsource/jetbrains-mono/latin-400.css"
import "@fontsource/jetbrains-mono/latin-700.css"
import "@fontsource/ibm-plex-sans/latin-400.css"
import "@fontsource/ibm-plex-sans/latin-500.css"
import "@fontsource/ibm-plex-sans/latin-700.css"
import "@fontsource/ibm-plex-mono/latin-400.css"
import "@fontsource/ibm-plex-mono/latin-700.css"
import "@fontsource/fraunces/latin-400.css"
import "@fontsource/fraunces/latin-400-italic.css"
import "@fontsource/fraunces/latin-600.css"
import "./styles/lab.css"
// The clocks' display optical size: the variable Inter's opsz axis, as
// scootui instances it natively (font::Spec::display). Latin only.
import "./styles/inter-display.css"
// The agent bridge must exist before the app renders (it hears components
// as they are created).
import "./agent"
import { createApp } from "vue"
import App from "./App.vue"

createApp(App).mount("#app")
