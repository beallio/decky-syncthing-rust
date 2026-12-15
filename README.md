# Syncthing (Rust)

Keep an eye on [Syncthing](https://syncthing.net/) without leaving Gaming Mode on your Steam Deck.

Syncthing copies your files (game saves, screenshots, anything you like) between your devices automatically. This [Decky](https://decky.xyz/) plugin lets you start and stop Syncthing, see whether your folders are up to date, and open Syncthing's own web page, all from Steam's Settings menu. It can also start Syncthing for you automatically.

It started as a lighter, faster remake of Capypara's [Decky Syncthing](https://github.com/theCapypara/steamdeck-decky-syncthing) plugin. It uses much less memory and stays fully asleep when it has nothing to do, which is easier on your battery.

Since version 0.3.0 it is its own project (a "hard fork"): it gets its own updates and new features, and changes to the original plugin are not copied over. Thanks to Capypara for the original plugin.

## Where to Find It

Everything lives in Steam's Settings now. The plugin does **not** show up in the Quick Access menu (the **···** button).

1. Press the **STEAM** button and select **Settings**.

   ![The Steam menu with Settings selected](docs/images/steam-menu.png)

2. Scroll to the bottom of the list on the left and select **Syncthing**. It sits just below **Developer** (or at the very end, if Developer Mode is off).

   ![Steam Settings with the Syncthing page open](docs/images/settings-syncthing.png)

## Before You Start: Get Syncthing

The plugin controls Syncthing, but it does not install it. Install Syncthing once in Desktop Mode (**STEAM** button > **Power** > **Switch to Desktop**), then come back to Gaming Mode.

**SyncThingy (recommended):**

1. Open **Discover** and install [SyncThingy](https://flathub.org/apps/com.github.zocker_160.SyncThingy).
2. Open SyncThingy once and turn on its background service.

**Syncthing Tray:**

1. Open **Discover** and install [Syncthing Tray](https://flathub.org/apps/io.github.martchus.syncthingtray).
2. Open it once so Syncthing can get ready, then stop Syncthing and quit the app.

**Syncthing GTK:**

1. Open **Discover** and install [Syncthing GTK](https://flathub.org/apps/me.kozec.syncthingtk).
2. Open it once, then stop Syncthing and quit the app. This step is important: right-click the tray icon, select **Stop Syncthing**, then select **Quit** in the "Syncthing has been shut down" window.

Already using another setup? See [Advanced Syncthing installs](docs/DEVELOPMENT.md#advanced-syncthing-installs).

## Install the Plugin

1. Using the original **Syncthing** plugin? Remove it first: open Decky's settings (the gear icon), go to **Plugins**, find **Syncthing**, and select **Uninstall**. Your old settings are copied over for you.
2. Download `decky-syncthing-rust.zip` from the [latest release](https://github.com/beallio/decky-syncthing-rust/releases/latest). Get the file with that exact name, not "Source code".
3. In Decky's settings, open **Developer** > **Install Plugin from ZIP File** and pick the file you downloaded.

## First-Time Setup

1. Open **Settings** > **Syncthing** and select **Run Setup**.
2. Pick how you installed Syncthing. For SyncThingy, pick the first option.

   ![The setup wizard showing the ways Syncthing can be installed](docs/images/setup-wizard.png)

3. Most details fill in by themselves. Follow the steps to the end.

When you finish, you go back to the Syncthing settings page.

## Everyday Use

Open **Settings** > **Syncthing** any time to check on things.

![The Syncthing settings page showing Syncthing running and two folders](docs/images/settings-status.png)

- **Syncthing**: Shows whether Syncthing is running. Press **Stop** or **Start** to turn it off or on.
- **Web UI**: Press **Open** to see Syncthing's own page, where you add folders and devices.
- **Folders**: Each folder shows its sync status at a glance:
  - Green: up to date.
  - Blue: busy (syncing or scanning).
  - Red: something needs your attention.
  - Grey: paused or not shared with another device.

Further down the page:

- **Start Syncthing**: Choose **At boot** (when the Deck turns on), **In Game Mode** (only while you are in Gaming Mode), or **Disabled** (only when you press Start).
- **Keep running in Desktop Mode**: Turn this on if Syncthing should keep syncing after you switch to Desktop Mode.
- **Setup wizard**: Run setup again if you change how Syncthing is installed.
- **Launch**, **Connection**, and **Advanced**: Filled in by the setup wizard. You normally do not need to change these.
- **About**: Shows which version of the plugin you have.

## Troubleshooting

- **I can't find Syncthing in the Quick Access menu.** That's expected. It moved to **Settings** > **Syncthing**.
- **There is no Syncthing row in Settings.** A Steam or Decky update may have changed things. Syncthing keeps syncing in the background, but you can't change its settings until the plugin gets an update. Check for a [newer release](https://github.com/beallio/decky-syncthing-rust/releases/latest).
- **The page says "Syncthing is not set up".** Select **Run Setup** and follow the wizard.
- **The web UI won't open.** Make sure Syncthing is running, then run the setup wizard again so it can find the right connection details.
- **My folders don't show.** Start Syncthing first. The folder list appears once it is running.

## For Developers

Build steps, release process, design notes, and performance numbers are in [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).
