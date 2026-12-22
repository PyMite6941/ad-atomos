---
layout: page
title: Getting started
permalink: /getting-started/
---

## Install

You need a graphics driver that supports Vulkan, DirectX 12 or Metal (any computer from
the last several years). From the project folder:

```
./install.sh
```

It checks for Rust and anything else it needs, tells you what is missing, builds the
app and adds it to your app menu. On Windows, run it in Git Bash.

## Pin it

- **Windows:** open Start, type *Ad Atomos*, right-click it, choose **Pin to taskbar**.
- **macOS:** open *Ad Atomos* from the Applications folder in your home folder,
  right-click its Dock icon, choose **Options → Keep in Dock**.
- **Linux:** find *Ad Atomos* in your app menu, right-click it, choose **Pin to Dash**,
  **Add to favourites** or similar.

## First steps

1. The app opens on a drop of pond water. Cells swim, and flash yellow when they tumble
   to a new direction.
2. In the **Environment** window, choose **Presets → Microbes: Chemotaxis choice** and
   set the speed to 10×. Cells drift away from the red repellent toward the green food.
3. Press `2` for DNA and drag **Temperature** above the "Melts near" value.
4. Press `3` for atoms, raise the temperature and watch the cluster boil apart.

A guided tour opens the first time you start the app (and the web page); reopen it
any time with the **Tutorial** button in the top bar. Press `F1` for help.
