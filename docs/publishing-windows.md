# Publishing on Windows

Ad Atomos ships two ways on Windows. Both come from the same `ad-atomos.exe`, which
carries its icon, version, publisher (PyMite6941) and an application manifest
(Windows 10/11, sharp on scaled displays, never asks for administrator rights).

| | Microsoft Store | Download (GitHub Releases) |
|---|---|---|
| File | `Ad-Atomos-<version>-x64.msix` | `Ad-Atomos-Setup.exe`, `Ad-Atomos-windows-x64.zip` |
| Signing | Microsoft signs it for you, free | Unsigned: SmartScreen warns until you buy a code-signing certificate (or the file builds a reputation) |
| Updates | Automatic through the Store | Users download the new installer |

## 1. Microsoft Store

1. **Register** as a developer in [Partner Center](https://partner.microsoft.com/dashboard)
   (individual account; check the current fee there).
2. **Reserve the name** "Ad Atomos" (Apps and games → New product → MSIX or PWA app).
3. Open **Product management → Product identity** and copy `Package/Identity/Name`
   and `Package/Identity/Publisher`.
4. **Build the package** on Windows with the Windows SDK installed:

   ```powershell
   .\packaging\windows\make-msix.ps1 -IdentityName "<Identity Name>" -Publisher "<CN=...>" -PublisherDisplayName "PyMite6941"
   ```

   This writes `dist\Ad-Atomos-<version>-x64.msix`. Or let the release workflow build
   it: set the repository variables `MSIX_IDENTITY_NAME` and `MSIX_PUBLISHER`
   (Settings → Secrets and variables → Actions → Variables), then push a `v*` tag.
5. **Create a submission**:
   - *Packages*: upload the .msix (unsigned is right: the Store signs it).
   - *Store listings*: paste from [`packaging/windows/store-listing.md`](../packaging/windows/store-listing.md);
     screenshots are in `assets/store/`, the logo kit in `assets/logo/`.
   - *Properties*: category **Education** (subcategory Science) or Developer tools;
     privacy policy URL **https://ad-atomos.vercel.app/privacy**.
   - *Age ratings*: answer the questionnaire (no violence, no user content, no
     purchases, no data collection).
   - *Pricing and availability*: free, all markets.
   - Partner Center asks why the app needs `runFullTrust`: it is a regular desktop
     (Win32) program packaged as MSIX.
6. **Submit.** Certification usually takes a few days; you get an email either way.

For each update, raise `version` in `Cargo.toml` (the Store needs a higher version
every time), rebuild the package and create a new submission.

**Trying the package on your own PC first** needs it signed with a certificate your
PC trusts (`-Certificate my.pfx -Password ...`), which means adding a test certificate
to Windows' trusted list. You can skip this: the Store runs its own tests.

## 2. Download from GitHub Releases

Push a tag such as `v1.0.0`. The release workflow tests and builds every system and
attaches the files to a GitHub release:

```bash
git tag v1.0.0
git push origin v1.0.0
```

`Ad-Atomos-Setup.exe` installs for the current user (no administrator rights) into
`%LOCALAPPDATA%\Programs\Ad Atomos`, adds a Start menu entry (right-click → Pin to
taskbar / Pin to Start), offers a desktop shortcut and registers an uninstaller.
Settings and saved environments live in `%LOCALAPPDATA%\Ad Atomos` and survive
updates and uninstalls.

Until the installer is signed, Windows SmartScreen shows "Windows protected your PC"
on first run (More info → Run anyway). Signing it needs a code-signing certificate
from a certificate authority, or Azure Trusted Signing. The Store route avoids this.

## Logo

`python scripts/make_icon.py` redraws every logo file from code: the app icon (with
a simplified version for 16–32 px), the `.ico`/`.icns`, the Store tiles in
`packaging/windows/msix/Assets/`, the site favicon and the kit in `assets/logo/`
(icon, transparent mark, wordmark, logo on dark or transparent, 1280×640 banner).
