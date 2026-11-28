# Socket Chat — Action Showcase

> **Generated file — never hand-edit.** Regenerate with `python scripts/update_screenshot_gallery.py`; the action list comes from `docs/screenshots/showcase.json`, which `apps/native-gui-examples/tests/showcase_tours.rs` keeps in sync.

Example: [`gui_socket_chat`](../../apps/native-gui-examples/examples/gui_socket_chat.rs). Start any action directly with `NATIVE_GUI_SHOWCASE_STEP=<id> cargo run --features <backend> --example gui_socket_chat`.

**Sample data.** Event-driven duplex TCP echo chat session with multi-message preloaded conversation transcript surviving session disconnection and reconnects.

## Actions

- [Active socket chat session](#overview) — *Launch*
- [Compose chat message](#type-message) — *Message input › Typing*
- [Send chat message](#send-message) — *Send button*
- [Disconnect chat session](#disconnect-session) — *Disconnect button*
- [Reconnect chat session](#reconnect-session) — *Reconnect button*

<a id="overview"></a>

## Active socket chat session

**Trigger:** Launch · **Step id:** `overview`

Connected chat session with in-process echo server and populated transcript.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_socket_chat/overview.png"><img src="../screenshots/windows/showcase/gui_socket_chat/overview.png" width="480" alt="Socket Chat: Active socket chat session (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_socket_chat/overview.png"><img src="../screenshots/macos/showcase/gui_socket_chat/overview.png" width="480" alt="Socket Chat: Active socket chat session (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_socket_chat/overview.png"><img src="../screenshots/linux/showcase/gui_socket_chat/overview.png" width="480" alt="Socket Chat: Active socket chat session (Linux)"></a> |

<a id="type-message"></a>

## Compose chat message

**Trigger:** Message input › Typing · **Step id:** `type-message`

Composing a message in the input text field.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_socket_chat/type-message.png"><img src="../screenshots/windows/showcase/gui_socket_chat/type-message.png" width="480" alt="Socket Chat: Compose chat message (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_socket_chat/type-message.png"><img src="../screenshots/macos/showcase/gui_socket_chat/type-message.png" width="480" alt="Socket Chat: Compose chat message (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_socket_chat/type-message.png"><img src="../screenshots/linux/showcase/gui_socket_chat/type-message.png" width="480" alt="Socket Chat: Compose chat message (Linux)"></a> |

<a id="send-message"></a>

## Send chat message

**Trigger:** Send button · **Step id:** `send-message`

Sends chat message, updates transcript history, and clears input.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_socket_chat/send-message.png"><img src="../screenshots/windows/showcase/gui_socket_chat/send-message.png" width="480" alt="Socket Chat: Send chat message (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_socket_chat/send-message.png"><img src="../screenshots/macos/showcase/gui_socket_chat/send-message.png" width="480" alt="Socket Chat: Send chat message (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_socket_chat/send-message.png"><img src="../screenshots/linux/showcase/gui_socket_chat/send-message.png" width="480" alt="Socket Chat: Send chat message (Linux)"></a> |

<a id="disconnect-session"></a>

## Disconnect chat session

**Trigger:** Disconnect button · **Step id:** `disconnect-session`

Terminates TCP session while preserving conversation transcript.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_socket_chat/disconnect-session.png"><img src="../screenshots/windows/showcase/gui_socket_chat/disconnect-session.png" width="480" alt="Socket Chat: Disconnect chat session (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_socket_chat/disconnect-session.png"><img src="../screenshots/macos/showcase/gui_socket_chat/disconnect-session.png" width="480" alt="Socket Chat: Disconnect chat session (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_socket_chat/disconnect-session.png"><img src="../screenshots/linux/showcase/gui_socket_chat/disconnect-session.png" width="480" alt="Socket Chat: Disconnect chat session (Linux)"></a> |

<a id="reconnect-session"></a>

## Reconnect chat session

**Trigger:** Reconnect button · **Step id:** `reconnect-session`

Restores socket session against the existing shared transcript.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_socket_chat/reconnect-session.png"><img src="../screenshots/windows/showcase/gui_socket_chat/reconnect-session.png" width="480" alt="Socket Chat: Reconnect chat session (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_socket_chat/reconnect-session.png"><img src="../screenshots/macos/showcase/gui_socket_chat/reconnect-session.png" width="480" alt="Socket Chat: Reconnect chat session (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_socket_chat/reconnect-session.png"><img src="../screenshots/linux/showcase/gui_socket_chat/reconnect-session.png" width="480" alt="Socket Chat: Reconnect chat session (Linux)"></a> |
