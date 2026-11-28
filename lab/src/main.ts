import "@fontsource/noto-sans-mono/400.css"
import "@fontsource/noto-sans-mono/700.css"
import "@fontsource/fira-code/400.css"
import "@fontsource/fira-code/700.css"
import "./styles/lab.css"
// The agent bridge must exist before the app renders (it hears components
// as they are created).
import "./agent"
import { createApp } from "vue"
import App from "./App.vue"

createApp(App).mount("#app")
