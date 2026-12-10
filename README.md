<p align="center">
  <img src="marketing/public/assets/ousia-ring.svg" alt="Ousia ring logo" width="80" height="80" />
</p>

Ousia helps you analyze and revise complex texts with AI. Bring your own writing
or import an article from a link, then explore the feedback in conversation.
Review suggested edits and decide what to keep.

- **Mac App Store** · macOS · Coming soon
- **Microsoft Store** · Windows · Coming soon

<!-- Replace the availability text above with the real store links when published. -->

<details>
<summary>Installation</summary>

After installing, open Settings and sign in with ChatGPT to analyze and discuss
texts. You choose the model and reasoning depth. Writing and saving documents
work without signing in.

**Build from source**

Install Git, Node.js/npm, Rust, curl, and your platform's Tauri prerequisites. From the
repository root, run:

```sh
git submodule update --init --recursive
npm ci
npm run tauri dev
```

The launcher builds the Codex computation helper, then starts the frontend and
native app. Codex comes from the pinned public upstream release without local
patches.

See [design/README.md](design/README.md) for the source design map and
[the desktop release checklist](design/research/release_checklist.md) for
platform verification.

</details>

[MIT License](LICENSE). Third-party code and assets retain their own licenses.
