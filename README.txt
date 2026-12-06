MNX KEYBOARD
by Monsif biy

A system keyboard for Android 15 and newer, written in Rust, with real liquid glass:
the keys bend, blur and light up what is behind them. English and Arabic, Dark
(AMOLED black) and Light. No Google Play Services, no WebView, no network permission
for typing.

It is built on mnx-glass, my own Vulkan UI library, which lives in this repository
too (crates/mnx-glass).


FEATURES
  Keyboard
    - English and Arabic layouts (Arabic has 11 columns with room for the finger)
    - Liquid glass keys: frost, bend and shine can be tuned live in the app
    - Dark theme in pure AMOLED black, Light theme, or follow the system
    - Background: black, aurora colours, or your own photo behind the glass
    - See-through mode: blurs the real app behind the keyboard (Android 12+, when the
      phone allows window blur)
    - Long press a key for accents and alternates, slide trail, press animations
    - Bar above the keys: Paste / Select all / Copy, or word suggestions while typing
    - Word predictor in Rust: built-in English, Arabic and Moroccan Arabic (Darija)
      words, typo correction, and learning from what you type (stored on the phone)
    - Emoji panel with categories and recents
  App (same APK)
    - Home: enable the keyboard and pick it as the input method
    - Look: theme, glass editor with live preview, background, photo
    - System: memory in use, cache, haptics, in-app update
    - Logs: optional logs that you can send as a GitHub issue

DESIGN GOALS
  - About 50 MB of RAM at runtime (like a plain keyboard), tuned for the Samsung
    Galaxy A06 (Mali-G52)
  - Rust for everything; Kotlin only for the few things Android only allows from Java
  - Original design: every file small, one job per file


INSTALL
  1. Open the Releases page of this repository and download MNX-KEYBOARD.apk
     (check it against MNX-KEYBOARD.apk.sha256 if you want).
  2. Install it, open the app, follow Home: enable "MNX Keyboard", then choose it.


BUILD YOURSELF
  GitHub Actions builds and signs a release on every push to main
  (see .github/workflows/keyboard.yml). To sign with your own key, add these
  repository secrets: MNX_KEYSTORE_B64 (the keystore, base64) and
  MNX_KEYSTORE_PASSWORD. Without them the APK is signed with a throwaway key.

  Local build (needs the Android SDK and NDK):
    rustup target add aarch64-linux-android
    cargo install cargo-ndk
    cargo test -p mnx-keyboard
    (then the Gradle project in apps/mnx-keyboard/android packages the library)

  Headless render without a phone (uses a software Vulkan driver):
    cargo run --release -p glass-headless -- out.ppm 1080 840 40


REPOSITORY LAYOUT
  crates/mnx-glass        the glass UI library (Vulkan, shaders, text, animation)
  apps/mnx-keyboard       the keyboard and its settings app
  apps/mnx-keyboard/android   the thin Kotlin/Gradle shell
  tools/glass-headless    renders frames on a computer for checking
  tools/mnx-keygen        signing key helper
  journal/decisions       why each step was done, one file per decision


PRIVACY
  The keyboard never sends what you type anywhere. Learned words stay in the app's
  private folder. Logs stay on the phone unless you press "Send to GitHub", which
  only copies the text and opens a prefilled issue that you review and submit.


LICENSE
  MNX Open License 1.0 (see LICENSE.txt). Short version: you can use, change, share
  and even sell it. You must keep my name (Monsif biy) at the top of the files, keep
  the license text, say when you changed something, and credit "Based on MNX by
  Monsif biy" in your product.


بالدارجة
  MNX Keyboard هو clavier ديال Android مكتوب بـ Rust، بـ liquid glass حقيقي، بالعربية
  والإنجليزية، Dark AMOLED و Light. تقدر تحمل APK من Releases. الكود مفتوح: تقدر
  تهزو وتعدلو وتبيعو، بشرط تبقى سمية Monsif biy فوق الملفات وتحط الكريدي فالتطبيق.


Copyright (c) 2026 Monsif biy (GitHub: monsif205)
