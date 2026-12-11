<script setup lang="ts">
// lab_describe_greeter, for a person: what the greeter mock can show, and
// what it shows now. Live.
import { computed } from "vue"
import { lab } from "../../agent"
import { OTHER_USER } from "../../scene/auth/types"
import CopyJson from "./CopyJson.vue"

const d = computed(() => lab.describeGreeter())
</script>

<template>
  <dl class="l-ref-dl">
    <dt>Directions</dt>
    <dd>{{ d.variants.map((v) => `${v.title}${v.default ? " (default)" : ""}`).join(", ") }}</dd>
    <dt>Scenarios</dt>
    <dd>{{ d.scenarios.join(", ") }}</dd>
    <dt>Field states</dt>
    <dd>{{ d.fieldStates.join(", ") }}</dd>
    <dt>User modes</dt>
    <dd>{{ d.users.join(", ") }}</dd>
    <dt>Listed users</dt>
    <dd>{{ d.listedUsers.map((u) => (u === OTHER_USER ? "Other… (\\u0000other)" : u)).join(", ") }}</dd>
    <dt>Sessions</dt>
    <dd>{{ d.sessions.join(", ") }}</dd>
    <dt>Power actions</dt>
    <dd>{{ d.power.join(", ") }} (confirm: {{ d.confirms.join(", ") }})</dd>
    <dt>Bounds</dt>
    <dd>the newest {{ d.bounds.messages }} messages, {{ d.bounds.messageBytes }} bytes each; names {{ d.bounds.nameBytes }} bytes</dd>
  </dl>
  <h4 class="l-ref-h">Now</h4>
  <dl class="l-ref-dl">
    <dt>Open</dt>
    <dd>{{ d.current.open ? "yes" : "no" }}</dd>
    <dt>Direction, scenario</dt>
    <dd>{{ d.current.variant }}, {{ d.current.scenario }}</dd>
    <dt>Users</dt>
    <dd>{{ d.current.users }}{{ d.current.users === "list" ? `, ${d.current.user === OTHER_USER ? "Other…" : d.current.user} chosen` : "" }}</dd>
    <dt>Session</dt>
    <dd>{{ d.sessions[d.current.session] ?? d.current.session }}{{ d.current.sessionOpen ? ", menu open" : "" }}</dd>
    <dt>Caps Lock</dt>
    <dd>{{ d.current.caps ? "on" : "off" }}</dd>
    <dt>Power confirm</dt>
    <dd>{{ d.current.confirm ?? "none" }}</dd>
    <dt>Lockout</dt>
    <dd>{{ d.current.lockoutSeconds }} s</dd>
    <dt>PAM messages</dt>
    <dd>{{ d.current.pam === null ? "the sample" : d.current.pam.length ? d.current.pam.join(" / ") : "none" }}</dd>
    <dt>Fields shown</dt>
    <dd>{{ d.view.fields.map((f) => `${f.prompt} (${f.state})`).join(", ") || "none" }}</dd>
    <dt>Messages shown</dt>
    <dd>{{ d.view.messages.map((m) => m.text).join(" / ") || "none" }}</dd>
  </dl>
  <CopyJson what="greeter" :data="() => lab.describeGreeter()" />
</template>
