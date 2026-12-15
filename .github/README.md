# M-Assist

Programm für Fernwartung. M-Assist ist eine angepasste Fassung von [RustDesk](https://github.com/rustdesk/rustdesk) mit fest eingebautem eigenem Server und eigenen, signierten Updates. Es ist kein Produkt der RustDesk-Entwickler und wird von ihnen nicht unterstützt.

- Was anders ist und warum: [CHANGES.md](../CHANGES.md)
- Sicherheit, Prüfprotokoll, Probleme melden: [SECURITY.md](../SECURITY.md)
- Originalbeschreibung von RustDesk: [README.md](../README.md)

## Herunterladen

Unter [Releases](https://github.com/MrMarkus42/m-assist/releases/latest):

| System | Datei |
|---|---|
| Windows (64 Bit) | `m-assist-<Version>-x86_64.exe` |
| Debian, Ubuntu (64 Bit) | `m-assist-<Version>-x86_64.deb` |
| Andere Linux-Systeme (64 Bit) | `m-assist-<Version>-x86_64.AppImage` |
| macOS mit Apple-Prozessor | `m-assist-<Version>-aarch64.dmg` |
| macOS mit Intel-Prozessor | `m-assist-<Version>-x86_64.dmg` |

Neben jeder Datei liegt eine `.sha256`-Datei zum Prüfen des Downloads. Die Programme haben noch kein Herstellerzertifikat, Windows und macOS fragen beim ersten Start deshalb nach.

## Updates

Das installierte Programm (Windows und deb) sucht einmal am Tag hier nach einer neuen Version, wenn "Auto update" eingeschaltet ist. Das ist voreingestellt und lässt sich in den Einstellungen ausschalten. Angenommen werden nur Updates mit gültiger Signatur. AppImage und macOS bitte von Hand aktualisieren.

## Bauen

Gebaut wird mit GitHub Actions, gestartet auf einem Tag, der der Version in `Cargo.toml` entspricht:

```sh
gh workflow run m-assist-checks.yml --ref m-assist
gh workflow run m-assist-release.yml --ref <Version>
```

Das Ergebnis ist ein Entwurf. Veröffentlicht wird von Hand, nachdem `m-assist-update.json` mit minisign signiert wurde. Die benötigten Variablen stehen am Anfang von `.github/workflows/m-assist-release.yml`.

Tests: `cargo test --locked --lib`

## Lizenz

AGPL-3.0 wie RustDesk, siehe [LICENCE](../LICENCE). Der Quelltext jeder Version liegt unter dem gleichnamigen Tag.
