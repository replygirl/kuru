<script setup lang="ts">
defineProps<{ name: string }>();
</script>

<template>
  <svg
    viewBox="0 0 24 24"
    aria-hidden="true"
    focusable="false"
    fill="none"
    stroke="currentColor"
    stroke-width="1.75"
    stroke-linecap="round"
    stroke-linejoin="round"
  >
    <g v-if="name === 'right'"><path d="M4 12h16m-6-6 6 6-6 6" /></g>
    <g v-if="name === 'reset'"><path d="M3 10a9 9 0 1 1 1.3 7M3 4v6h6" /></g>
    <g v-if="name === 'download'">
      <path d="M12 3v12M7 10l5 5 5-5M3 15v4a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-4" />
    </g>
    <g v-if="name === 'link'">
      <circle cx="12" cy="5" r="3" />
      <circle cx="5" cy="18" r="3" />
      <circle cx="19" cy="18" r="3" />
      <path d="m10.5 7.6-4 7.7m7-7.7 4 7.7M8 18h8" />
    </g>
    <g v-if="name === 'setting'">
      <path d="M3 6h3m5 0h10M3 18h10m5 0h3" />
      <circle cx="8.5" cy="6" r="2.5" />
      <circle cx="15.5" cy="18" r="2.5" />
    </g>
    <g v-if="name === 'user'">
      <circle cx="12" cy="7" r="4" />
      <path d="M4.5 21v-2a6 6 0 0 1 6-5h3a6 6 0 0 1 6 5v2" />
    </g>
    <g v-if="name === 'project'">
      <path d="M3 7a2 2 0 0 1 2-2h5l2 3h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Zm0 4h18" />
    </g>
    <g v-if="name === 'local'">
      <rect x="4" y="4" width="16" height="13" rx="2" />
      <path d="M2 20h20" />
    </g>
    <g v-if="name === 'mise'">
      <g fill="currentColor" stroke="none">
        <path d="m1 17 7-11h4L5 17zM7 17l7-11h4l-7 11zM13 17l7-11h4l-7 11z" />
      </g>
    </g>
    <g v-if="name === 'brew'">
      <path
        d="M4 9v10q0 2 2 2h8q2 0 2-2V9m0 2h2a3 3 0 0 1 0 6h-2m-8-5v5m4-5v5M4 9a2.5 2.5 0 0 1 .2-5 3.2 3.2 0 0 1 5.3-.8A2.9 2.9 0 0 1 14 4a2.5 2.5 0 1 1 1.3 5H4z"
      />
    </g>
    <g v-if="name === 'npm'">
      <path
        fill="currentColor"
        stroke="none"
        fill-rule="evenodd"
        d="M1 5.8h22v10.3H12v1.8H7v-1.8H1zm1.6 1.7v7H6v-5h1.3v5h1.4v-7zm7.6 0v8.6h1.6v-1.6h3.4v-7zm2.2 2h1v3.2h-1zm4-2v7H18v-5h.7v5H20v-5h.6v5h1v-7Z"
      />
    </g>
    <g v-if="name === 'unix'">
      <rect x="2" y="4" width="20" height="16" rx="2" />
      <path d="m6 9 3 3-3 3m6 0h5" />
    </g>
    <g v-if="name === 'windows'">
      <path
        fill="currentColor"
        stroke="none"
        d="M2.5 5 11 3.8V11H2.5zM12.5 3.6 22 2v9h-9.5zM2.5 12.5H11v7.6L2.5 19zm10 0H22V22l-9.5-1.6z"
      />
    </g>
    <g v-if="name === 'codex'">
      <path
        d="M21 11.5c0 5-3.8 8.5-9 8.5-1.5 0-2.8-.2-4-.8L3 21l1.3-5.1A8.3 8.3 0 0 1 3 11.5a9 8.5 0 0 1 18 0Z"
      />
      <path d="M8 10h8m-8 4h5" />
    </g>
    <g v-if="name === 'responses'"><path d="m6 7-5 5 5 5m12-10 5 5-5 5M15 3 9 21" /></g>
    <g v-if="name === 'anthropic'">
      <path
        fill="currentColor"
        stroke="none"
        fill-rule="evenodd"
        d="M.8 19 6.9 4.5h4.4L17.4 19h-3.7l-1.2-3H5.8l-1.2 3zm6.3-6.2h4.1L9.1 7.5zM13.7 4.5h3.7L23.6 19h-3.8z"
      />
    </g>
    <g v-if="name === 'compatible'">
      <rect x="2.5" y="3" width="19" height="7.2" rx="2" />
      <rect x="2.5" y="13.8" width="19" height="7.2" rx="2" />
      <path d="M6 6.6h.5M6 17.4h.5" />
    </g>
  </svg>
</template>

<style scoped>
svg {
  width: 1.15em;
  height: 1.15em;
  flex: none;
}
</style>
