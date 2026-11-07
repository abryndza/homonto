# Plan projektu: harness

Agent harness dla LLM w Rust: TUI z czatem, w którym model sam używa tools (pliki, wyszukiwanie, bash) pod kontrolą systemu uprawnień.

## MVP

- TUI: czat, input, streaming odpowiedzi na żywo.
- Streaming po SSE (własny parser).
- Tools: `read`, `write`, `edit`, `glob`, `grep`, `bash`.
- Analiza statyczna bash: parse (`tree-sitter-bash`) + allowlista komend read-only. Jeśli każda część komendy jest read-only, to auto-allow, inaczej pytamy usera.
- System uprawnień, który da się rozbudować (trait `PermissionPolicy`). W MVP tylko manual mode: odczyt zawsze dozwolony, zapis i exec wymagają accepta.
- Tools wykonywane jeszcze w trakcie streamingu (te, które się da: read-only).

## Później (jeśli starczy czasu)

- Prosty sandbox dla bash (bubblewrap: zapis tylko w cwd, bez sieci).
- Skills.
- Bardziej zaawansowany config (TOML: provider, tryb permissions, reguły allow/deny).

## Jak MVP spełnia kryteria oceny

| Kryterium | Co w MVP to pokrywa | Co zobaczy prowadzący |
|---|---|---|
| **Usability (2)** | Jedna komenda startu. Config Azure przez env (`AZURE_OPENAI_ENDPOINT`, `…_KEY`, `…_DEPLOYMENT`). Dockerfile. | README z krokami „zbuduj → uruchom → przetestuj”. Demo na zajęciach. |
| **Usage of Rust functionalities (3)** | async (`tokio`, `select!`, kanały, `JoinSet`). TUI (`ratatui`, `crossterm`). Traits z dynamic dispatch (`Provider`, `Tool`, `PermissionPolicy`). Serde dla JSON schema tools. `tree-sitter-bash`. Testy unit + integracyjne. | Kod z trait objects, async streams, enumami stanów i obsługą błędów (`thiserror`/`anyhow`). Testy w `cargo test`. |
| **Programming challenges (3)** | 1) Parser SSE odporny na chunki pocięte w dowolnym miejscu. 2) Składanie tool calls z delt (argumenty JSON przychodzą kawałkami). 3) Read-only tools uruchamiane w trakcie streamingu, równolegle, z zachowaniem kolejności wyników. 4) Analiza bash: rozbicie pipes/`&&`/subshell i decyzja allow/ask. 5) Event loop TUI, który nie blokuje się na streamie ani na dialogu permissions. | Testy trudnych przypadków. ADR-y w `docs/adr/` z decyzjami projektowymi. |
| **Size of project (1)** | 6 tools, provider, permissions, TUI, agent loop, mock. Extras na koniec. | Lista features w README. |
| **Quality of code (1)** | Moduły według odpowiedzialności (`provider/`, `agent/`, `tools/`, `permissions/`, `tui/`). Reguły z `docs/agents/project-rules.md`. CI: `fmt`, `clippy -D warnings`, `test`. | Czysty `clippy`, mało `pub`, brak `unwrap`. |

## Harmonogram

### Tydzień 0: 2–5.11 (termin: czw 5.11, pomysły)

- Opis pomysłu dla prowadzącego (1 strona): cel, MVP, extras, jak spełnia kryteria.
- Sprawdzić deployment Azure: Chat Completions czy Responses API, czy działa streaming + tool calls.
- Szkielet: zależności (`tokio`, `ratatui`, `crossterm`, `reqwest`, `serde`, `thiserror`, `anyhow`, `tracing`), moduły `provider/`, `agent/`, `tools/`, `permissions/`, `tui/`.
- CI: `fmt`, `clippy -D warnings`, `test`.
- **Done gdy:** `cargo run` otwiera pusty TUI, `q` go zamyka, CI jest zielone.

### Tydzień 1: 6–12.11 (akceptacja tematu do 13.11)

- Typy domenowe: `Message`, `ContentBlock` (text / tool_call / tool_result), `ToolSpec`.
- Parser SSE (bajty → eventy). Testy: chunk pocięty w środku linii, kilka eventów w jednym chunku, CRLF, komentarze, `[DONE]`.
- Trait `Provider`: `stream(request) -> Stream<StreamEvent>`. `StreamEvent`: `TextDelta`, `ToolCallStart`, `ToolCallArgsDelta`, `ToolCallEnd`, `Done { usage }`.
- Klient Azure: URL z deployment + api-version, header `api-key`, mapowanie na `StreamEvent`.
- Składanie tool calls z delt.
- Mock provider: odtwarza eventy z pliku JSON.
- Debug CLI: `--print "prompt"` wypisuje stream na stdout.
- Wysłać ostateczny opis do akceptacji.
- **Done gdy:** odpowiedź z Azure streamuje się w terminalu, a testy parsera przechodzą.

### Tydzień 2: 13–19.11

- Event loop: `AppEvent` (klawisz, tick, event agenta) i `tokio::select!`. Agent działa w osobnym tasku, komunikacja przez `mpsc`.
- TUI: lista wiadomości (zawijanie, scroll), pole input, status bar (model, stan: idle / streaming / czeka na accept), `Ctrl+C` przerywa stream.
- Agent loop: request → stream → tool calls → wyniki → kolejny request. Limit iteracji.
- Trait `Tool`: nazwa, opis, JSON schema, `kind()` (`ReadOnly` / `Write` / `Exec`), `async run`.
- Tools: `read` (offset/limit, numery linii), `glob` i `grep` (crate `ignore` / `grep-*`, respektują `.gitignore`).
- Widok tool call w TUI: nazwa, skrócone argumenty, zwinięty wynik.
- **Done gdy:** pytasz o repo, a agent sam czyta i przeszukuje pliki, potem odpowiada.

### Tydzień 3: 20–26.11

- `write` i `edit` (`old_string` musi wystąpić dokładnie raz, potem pokazujemy diff).
- `bash`: `tokio::process`, timeout, limit outputu, kill przy timeout lub `Ctrl+C`.
- Trait `PermissionPolicy` → `Allow` / `Ask` / `Deny`. `ManualPolicy`: `ReadOnly` → `Allow`, reszta → `Ask`.
- Dialog w TUI: diff dla `edit`/`write`, komenda dla `bash`, odpowiedź tak/nie. Agent czeka na nią przez `oneshot`.
- Odmowa wraca do modelu jako tool_result z błędem.
- **Done gdy:** agent edytuje plik po accepcie, a odmowa nie psuje rozmowy.

### Tydzień 4: 27.11–3.12 → MVP gotowe

- Analiza bash: `tree-sitter-bash` rozbija komendę na proste komendy (pipes, `&&`, `||`, `;`, subshell, `$(…)`). Redirect `>` liczy się jako zapis, więc → `Ask`.
- Allowlista read-only: `ls`, `cat`, `head`, `tail`, `wc`, `grep`, `rg`, `find` (bez `-exec`/`-delete`), `git status/log/diff/show`. Każda nieznana komenda → `Ask`.
- Testy tabelaryczne: komenda → oczekiwana decyzja.
- Tools w trakcie streamingu: po `ToolCallEnd` read-only tool startuje od razu (`JoinSet`). Write/exec czekają na koniec streamu i accept. Wyniki wracają w kolejności tool calls. Przerwanie streamu anuluje taski.
- Test z mock providerem: tool startuje przed `Done`.
- **Done gdy:** cały zakres MVP działa.

### Tydzień 5: 4–10.12

- Testy end-to-end: mock provider + `tempdir`.
- README: instalacja, config Azure, sterowanie w TUI, opis architektury. Do tego Dockerfile.
- ADR-y: parser SSE, tools w trakcie streamingu, permissions, analiza bash.
- Extra 1: sandbox bash przez bubblewrap.
- Zapas czasu na bugi.

### Tydzień 6: 11–17.12 (oddanie: czw 17.12)

- Extra 2: config TOML albo skills.
- `AI_USAGE.md`: deklaracja użycia AI.
- Scenariusz demo na zajęcia i jedna próba.
- Feature freeze 15.12. Do 17.12 już tylko poprawki.

### Opcjonalnie: do 14.01.2027

- Poprawiona wersja, tylko po ustaleniu z prowadzącym, jeśli pierwsza miała poważne braki.

## Otwarte

- Które API Azure: Chat Completions czy Responses. Od tego zależy klient z tygodnia 1.
- Jak liczą się punkty (10 w tabeli vs 24 za projekt).

## Propozycje

- W dialogu permissions opcja „tak na całą sesję” dla tej samej komendy lub pliku.
- Licznik tokenów i kosztu w status bar (dane z `Done { usage }`).
