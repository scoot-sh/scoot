<script setup lang="ts">
// The login form every direction places (ux-brief §2, "Greeter in the same
// grammar"), drawn with the auth kit's components (src/scene/auth/), the
// ones the lock screen draws: who signs in, the conversation's finished
// steps, the live prompt with its message row, then the session chip.
//
// Who, by how the user is chosen (greetView's `typed`, never the list's size):
// - typed (the default, nothing enumerated, or "Other…" from a list): the
//   kit's UserPicker as its typed "Username" capsule, then the password;
//   once the conversation starts the name is held (inert, still shown);
// - picked (the config's `users`): the kit's UserPicker, its menu (the
//   chosen user as the lock's row, the others in a list under it) in the
//   column directions, its avatar row in the centered ones (`who="stack"`).
//
// The password field is a picture that lab.setGreeter drives, as the lock
// mock's is: inert, so it takes no focus or keys (the kit's live field is
// the auth kit's greeter preview). The user picker (and the Username
// capsule until it is held) and the session chip are live and write back
// to the greeter's state; their focus rings are the kit's, drawn only when
// a key moves focus there.
import { computed, ref, watch } from "vue"
import { state } from "../../state"
import { GREET_SAMPLE, type GreetField, type GreetView } from "../../greet"
import { lockoutText } from "../../tokens/auth"
import AuthGlyph from "../auth/AuthGlyph.vue"
import MessageLine from "../auth/MessageLine.vue"
import PasswordField from "../auth/PasswordField.vue"
import SessionPicker from "../auth/SessionPicker.vue"
import UserPicker from "../auth/UserPicker.vue"
import { BOUNDS } from "../auth/text"
import { useAuthTheme } from "../auth/theme"
import type { AuthUser } from "../auth/types"

const props = withDefaults(defineProps<{ view: GreetView; who?: "rows" | "stack"; align?: "start" | "center"; sessionUp?: boolean; compact?: boolean }>(), {
  who: "rows",
  align: "start",
  sessionUp: false,
  compact: false,
})
const a = useAuthTheme()
const users: AuthUser[] = GREET_SAMPLE.users.map((u) => ({ user: u.name, name: u.full }))
const sessions: string[] = [...GREET_SAMPLE.sessions]
const nameField = computed(() => props.view.fields.find((f) => f.id === "user") ?? null)
const secret = computed(() => props.view.fields.find((f) => f.id === "secret")!)
const menuOpen = ref(false)
// What the Username capsule shows: the held name, or what was typed into it (the lab keeps no state for it).
const typedName = ref("")
watch(
  () => nameField.value?.text ?? "",
  (t) => (typedName.value = t),
  { immediate: true },
)

// A lockout whose countdown runs out live rests the field on "You can try
// again now." until the state changes, as the lock mock does (greetView
// says the same for lockoutSeconds 0, as an info line).
const over = ref(false)
watch(
  () => [state.greet.scenario, state.greet.lockoutSeconds, secret.value.state],
  () => (over.value = false),
)
const ended = computed(() => over.value && secret.value.state === "lockout")
// The field's own message: the failure, or the live countdown's end. The
// lockout line itself is the field's countdown from lockoutSeconds, never
// PAM's text; the info lines (PAM's notes, up to four) follow it.
const fieldMessage = computed(() => (ended.value ? lockoutText(0) : (props.view.messages.find((m) => m.kind === "error")?.text ?? null)))
const notes = computed(() => props.view.messages.filter((m) => m.kind === "info"))
const chars = (f: GreetField) => (f.echo ? [...(f.text ?? "")].length : f.dots)
</script>

<template>
  <div class="gform" :class="align" data-greet-form>
    <UserPicker
      v-if="view.chosen !== null"
      class="users"
      :users="users"
      :selected="view.chosen"
      :mode="who === 'stack' ? 'avatars' : 'menu'"
      :open="menuOpen"
      :rows="compact ? 4 : 5"
      data-greet-users
      @update:open="(o: boolean) => (menuOpen = o)"
      @select="(u: string) => (state.greet.user = u)"
      @choose="(u: string) => (state.greet.user = u)"
    />

    <!-- The typed name: the kit's Username capsule, held (inert) once the conversation starts. -->
    <div v-if="nameField" class="field" :inert="nameField.state === 'disabled' || undefined" :data-greet-field="nameField.id" :data-state="nameField.state">
      <UserPicker :users="[]" :selected="null" mode="typed" :typed="typedName" @update:typed="(v: string) => (typedName = v)" />
    </div>
    <div v-for="d in view.done" :key="d.label" class="done" :style="{ color: a.fg }">
      <AuthGlyph name="check" :size="16" :stroke="1.8" :style="{ color: a.accent }" />
      <span>{{ d.label }}</span>
    </div>
    <div class="field" inert :data-greet-field="secret.id" :data-state="ended ? 'idle' : secret.state" :data-echo="secret.echo">
      <PasswordField
        :state="ended ? 'idle' : secret.state"
        :chars="chars(secret)"
        :echo="secret.echo"
        :text="secret.text ?? ''"
        :prompt="secret.prompt"
        :message="fieldMessage"
        :caps="secret.caps"
        :layout="secret.echo || !view.layout ? null : view.layout.short"
        :paste-allowed="false"
        :lockout-seconds="state.greet.lockoutSeconds"
        :focused="secret.focused || ended"
        :compact="compact"
        busy="spinning"
        busy-text="Signing in…"
        :message-bound="BOUNDS.greeterMessage"
        @expired="over = true"
      >
        <template #lines>
          <MessageLine v-for="(m, i) in notes" :key="i" kind="info" :text="m.text" :bound="BOUNDS.greeterMessage" data-greet-message="info" />
        </template>
      </PasswordField>
    </div>

    <div v-if="view.sessionChip" class="under">
      <SessionPicker
        :sessions="sessions"
        :current="state.greet.session"
        :open="view.sessionOpen"
        :up="sessionUp"
        size="chip"
        data-greet-session
        @update:current="(i: number) => (state.greet.session = i)"
        @update:open="(o: boolean) => (state.greet.sessionOpen = o)"
      />
    </div>
  </div>
</template>

<style scoped>
.gform {
  display: flex;
  flex-direction: column;
  gap: 12px;
  width: var(--g-field-w);
}
.gform.center {
  align-items: center;
}
/* Not "who" or "picker": a child's root takes both scopes, and the kit's picker styles those names. */
.users {
  margin-bottom: 8px;
}
.center .users {
  align-items: center;
}
.done {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 24px;
  padding: 0 20px;
  font-size: 14px;
}
.under {
  display: flex;
  width: 100%;
}
.center .under {
  justify-content: center;
}
.center .field :deep(.lines) {
  align-items: center;
  text-align: center;
}
</style>
