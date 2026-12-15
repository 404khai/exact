# Retrying game inputs

To retry a refused input, give the send a string ID such as `sendGameMessage("world", "edit", patch, revision.toString())`. Keep the value in app state. The canvas’s `message=` action receives these JSON messages for tagged sends.

- `{"type":"inputBlocked","topic":"edit","requestId":"3","limit":"messages"}` identifies a send that would exceed 64 outstanding messages. The limit is `"bytes"` when the outstanding payloads would exceed 65,536 bytes.
- `{"type":"inputReady"}` arrives once when the worker frees space. Retry the values you retained. A large send can still block again. A closed canvas cannot wake its replacement.
- `{"type":"inputRefused","topic":"edit","requestId":"3"}` accompanies a non-capacity error. Check the canvas error before sending a corrected value.

The host never replays messages automatically. A preview can retain just the newest revision per file. A command log can keep each refused command in order. Three-argument sends keep the ordinary canvas error path.
