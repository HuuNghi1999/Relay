/**
 * All user-visible UI copy lives here so a second language can be added later
 * without touching components. English only for now. Copy follows the design
 * system voice: sentence case, direct, verb-first actions.
 */
export const strings = {
  app: { name: "Relay" },
  titleBar: {
    noAccount: "No account connected",
    minimize: "Minimize window",
    maximize: "Maximize window",
    restore: "Restore window",
    close: "Close window",
  },
  sync: {
    idle: "Not syncing",
  },
  nav: {
    compose: "Compose",
    composeDisabled: "Connect a Gmail account to compose",
    collapse: "Collapse sidebar",
    expand: "Expand sidebar",
    mailboxes: "Mailboxes",
    inbox: "Inbox",
    starred: "Starred",
    snoozed: "Snoozed",
    sent: "Sent",
    drafts: "Drafts",
    archive: "Archive",
    spam: "Spam",
    trash: "Trash",
    labels: "Labels",
    noLabels: "No labels yet",
    settings: "Settings",
    diagnostics: "Diagnostics",
    accountSwitcher: "No account connected",
  },
  mail: {
    searchPlaceholder: "Search mail, senders, or labels…",
    searchDisabled: "Search is available once an account is connected",
    emptyNoAccountTitle: "No Gmail account connected",
    emptyNoAccountBody: "Sign in with Google OAuth 2.0 to start syncing your inbox.",
    connectAccount: "Connect Gmail account",
  },
  settings: {
    title: "Settings",
    nav: "Settings sections",
    appearance: "Appearance",
    heading: "Appearance & preferences",
    appliesImmediately: "Changes apply immediately across all open windows without restarting.",
    themeMode: "Theme mode",
    themeModeHelp: "Choose Light, Dark, or follow your Windows system appearance.",
    light: { label: "Light mode", help: "Soft neutral surfaces" },
    dark: { label: "Dark mode", help: "Layered slate gray surfaces" },
    system: { label: "System default", help: "Follows Windows theme" },
    saveFailed: "Could not save your theme choice. Try again.",
  },
  common: {
    cancel: "Cancel",
    confirm: "Confirm",
    retry: "Retry",
    loading: "Loading",
  },
} as const;
