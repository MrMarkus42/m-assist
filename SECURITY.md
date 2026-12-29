# Sicherheit

## Problem melden

Bitte Schwachstellen nicht öffentlich beschreiben, sondern vertraulich über "Report a vulnerability" im Reiter [Security](https://github.com/MrMarkus42/m-assist/security) melden. Betrifft das Problem auch das ursprüngliche RustDesk, bitte zusätzlich dort melden, siehe [docs/SECURITY.md](docs/SECURITY.md).

Unterstützt wird immer nur die neueste Version.

## Was geschützt ist

- **Server:** Serveradressen und der öffentliche Schlüssel des Servers sind eingebaut und gesperrt. Dateien neben dem Programm oder ein geänderter Dateiname können das Programm nicht umleiten.
- **Updates:** Angenommen wird nur eine Update-Beschreibung aus diesem Repository mit gültiger minisign-Signatur. Version, Größe und SHA-256 der Datei müssen dazu passen. Der private Schlüssel liegt weder im Repository noch bei GitHub.
- **Downloads:** Zu jeder Datei gibt es eine SHA-256-Prüfsumme, zu jedem Release ab 1.5.5 eine Liste der Bestandteile (SBOM).
- **Verbindungen nach außen:**
  - der eingebaute Server
  - github.com, nur für die Update-Suche. Abschaltbar mit "Auto update" und "Check for software update on startup".
  - beim Aufbau direkter WebRTC-Verbindungen die von RustDesk vorgegebenen öffentlichen STUN-Server (Cloudflare, Google, Antisip, Nextcloud). Sie sehen die IP-Adresse, aber keine Inhalte. Abschaltbar mit der Option `enable-webrtc`, eigene Server mit `ice-servers`.
  - api.telegram.org, nur wenn jemand den Telegram-Bot für die Zwei-Faktor-Anmeldung einrichtet.

Noch nicht vorhanden: Herstellerzertifikate für Windows und macOS.

## Prüfprotokoll 1.5.5-2 (29.12.2026)

Gegenüber 1.5.5-1 sind der Bauablauf für macOS, die Bibliothek serde_json (mit der neuen Bibliothek zmij) und die Versionsnummer anders. Der eigene Programmcode ist gleich.

| Prüfung | Womit | Ergebnis |
|---|---|---|
| Tests | `cargo test --locked --lib` unter Linux | 268 von 268 bestanden |
| Schwachstellen der Bibliotheken | cargo audit, Datenbank vom 29.12.2026 | 28 Meldungen. Die beiden zu serde_json sind erledigt, neu ist eine zu zbus (siehe unten). Für die übrigen gilt die Bewertung bei 1.5.5 weiter. |
| Neue Bibliothek zmij 1.0.23 | Durchsicht des Quelltexts und des Bauskripts | Vom Autor von serde_json, MIT-Lizenz, vom 13.07.2026. Kein Netzwerk, kein Dateizugriff, das Bauskript fragt nur die Rust-Version ab. |
| Geheimnisse | gitleaks | keine Funde |
| Mac-Pakete Intel und ARM | Testbau mit Platzhalter-Servern auf macOS 26 (Intel) und macOS 15 (ARM) | Signatur vor der Korrektur ungültig, danach gültig, auch in der App aus dem fertigen dmg. Programm startet und läuft nach 20 Sekunden noch. |
| Start auf einem normalen Mac (ARM) | Testbau von Hand geöffnet | startet ohne die Meldung "beschädigt" |

Neue Meldung: zbus 3.15.2, RUSTSEC-2026-0724. Ein Programm auf demselben Linux-Rechner könnte die Verbindung zum Systembus D-Bus unterbrechen. M-Assist nutzt zbus nur als Aufrufer: Bildschirm wach halten, Herunterfahren, Symbol in der Taskleiste. Betroffen wären nur diese Funktionen, aus der Ferne geht es nicht. Für die Reihe 3 gibt es keine Korrektur. Offen, bis RustDesk auf eine neuere Hauptversion wechselt.

## Prüfprotokoll 1.5.5-1 (20.12.2026)

Gegenüber 1.5.5 sind nur die Versionsnummer, die Dokumentation, die Versionsprüfung im Bauablauf und die eingebauten Serveradressen anders. Programmcode und Bibliotheken sind gleich.

| Prüfung | Womit | Ergebnis |
|---|---|---|
| Tests | `cargo test --locked --lib` unter Linux | 268 von 268 bestanden |
| Schwachstellen der Bibliotheken | cargo audit, Datenbank vom 20.12.2026 | dieselben 29 Meldungen wie bei 1.5.5, keine neue. Die Bewertung unten gilt weiter. |
| Geheimnisse und statische Analyse | `m-assist-checks.yml` (gitleaks, CodeQL) | keine Geheimnisse gefunden. Dieselben 160 Meldungen zu Rust wie bei 1.5.5, keine neue, Bauabläufe ohne Funde. Die Bewertung unten gilt weiter. |

Offen: Die Korrektur für serde_json hält die Wartezeit von 14 Tagen noch nicht ein und kommt mit der nächsten Version.

## Prüfprotokoll 1.5.5 (15.12.2026)

| Prüfung | Womit | Ergebnis |
|---|---|---|
| Geheimnisse im Code | gitleaks 8.30.1 über alle eigenen Commits seit RustDesk 1.5.5 | keine Funde |
| Statische Analyse | CodeQL 4.39.5, Rust und Bauabläufe | Bauabläufe: keine Funde. Rust: 160 Meldungen, bewertet, keine echte Schwachstelle (siehe unten) |
| Schwachstellen der Bibliotheken | cargo audit 0.22.0 | 29 Meldungen offen, bewertet (siehe unten) |
| Tests | `cargo test --locked --lib` unter Linux, darunter Tests mit gefälschten Signaturen und fremden Update-Adressen | 268 von 268 bestanden |
| Übersetzung mit Rust 1.75 (Version des Baus) | `cargo check` | fehlerfrei |
| Änderungen von RustDesk 1.5.3 bis 1.5.5 | Durchsicht der 132 Commits nach Thema, gezielte Suche nach neuen Netzwerkzielen, Programmaufrufen, Telemetrie, Bauskripten; Änderungen an `hbb_common` und an den von RustDesk gepflegten Bibliotheken | nichts Verdächtiges. Es wurde nicht jede Zeile einzeln gelesen. |

### Bewertung der CodeQL-Meldungen

- 87 Meldungen "fester kryptografischer Wert": Testcode, dazu eine Stelle in der alten Sciter-Oberfläche (leeres Passwort als Vorgabe), die M-Assist nicht enthält.
- 35 Meldungen "Klartext im Log": Es geht um Benutzernummern, Sitzungsnummern, Geräteadressen und Benutzernamen, nicht um Passwörter oder Schlüssel.
- 34 Meldungen "ungültiger Zeiger": Aufrufe der Windows-Grafikschnittstelle und der Video-Bibliotheken aus RustDesk, bei denen das Werkzeug den Rückgabewert nicht nachvollziehen kann. Nicht von M-Assist geändert.
- 4 Meldungen "Zertifikatsprüfung abschaltbar": nur wirksam, wenn jemand den unsicheren TLS-Rückfall ausdrücklich einschaltet. Ab Werk ist er aus.

### Bewertung der offenen Meldungen zu Bibliotheken

| Bibliothek | Meldung | Bewertung |
|---|---|---|
| quinn-proto, quinn-udp | RUSTSEC-2026-0338 bis 0342, 0523, 0524, 0538 | In keinem der gebauten Programme enthalten. |
| quick-xml 0.31.0 | RUSTSEC-2026-0194, 0195 | In keinem der gebauten Programme enthalten. |
| libgit2-sys, libz-sys | RUSTSEC-2024-0013, 2026-0418 | Nur Hilfsmittel beim Bauen, nicht im Programm. |
| quick-xml 0.37.5 | RUSTSEC-2026-0194, 0195 | Wird beim Bauen für feste Wayland-Beschreibungen benutzt, keine fremden Daten. |
| quick-xml 0.30.0 | RUSTSEC-2026-0194, 0195 | Windows-Benachrichtigungen, liest keine fremden XML-Daten. |
| openssl 0.10.78 | RUSTSEC-2026-0474, 0476, 0477 | Betrifft AES-Schlüsselverpackung und OCSP-Adressen, beides wird nicht benutzt. Die Korrektur braucht Rust 1.80, gebaut wird mit 1.75. |
| serde_json 1.0.118 | RUSTSEC-2026-0650, 0659 | Betrifft die Funktion `raw_value` und Tabellen mit Wahrheitswert als Schlüssel, beides nicht in Benutzung. Die Korrektur ist erst acht Tage alt und kommt mit dem nächsten Update. |
| ringbuf 0.3.3 | RUSTSEC-2026-0293 | Betrifft nur Elemente mit eigenem Aufräumcode. Hier liegen darin Tonwerte (Zahlen). |
| curve25519-dalek 4.1.3, crypto-bigint 0.5.5 | RUSTSEC-2026-0620, 0387 | Nur im WebRTC-Teil von RustDesk. Offen, Korrektur nur mit neuer Hauptversion über RustDesk möglich. |
| url 2.5.2, idna 0.5.0 | RUSTSEC-2026-0592, 2024-0421 | Server- und Update-Adressen sind fest eingebaut. Offen, Korrektur bringt neue Abhängigkeiten mit. |
| time 0.3.36, 0.1.45 | RUSTSEC-2026-0009, 2020-0071 | Absturz möglich, kein Datenabfluss. Offen, Korrektur braucht neueres Rust beziehungsweise RustDesk. |
| users 0.11.0 | RUSTSEC-2025-0040 | Betrifft die Abfrage von Gruppenlisten. Es gibt keine Korrektur. |

### Offene Punkte

- Die Selbstaktualisierung unter Linux ist in Teilen geprüft (Signatur, Paketprüfung, Sitzungsabfrage, Weiterlaufen der Installation). Ein vollständiger Durchlauf auf einem echten System ist erst mit der nächsten Version nach 1.5.5 möglich.
- Meldungen zu Bibliotheken mit jeder neuen RustDesk-Version erneut prüfen.

## Prüfprotokoll 1.5.3 (02.12.2026)

Tests, Prüfsummen und Signatur des veröffentlichten Release waren in Ordnung. Schwachstellen-Scan, Geheimnissuche und statische Analyse wurden für diese Version nicht festgehalten und mit 1.5.5 nachgeholt. Der Scan am 15.12.2026 ergab für 1.5.3 43 Meldungen. Empfehlung: auf 1.5.5 aktualisieren.
