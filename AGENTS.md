# DarkColony — карта для разработчика

Единый мир 160×120 макро-гексов, 24–30 провинций, Rust-ядро + Unity URP-клиент. Важные правила и инварианты ниже; пошаговая инструкция для стороннего разработчика — в [README.md](README.md).

## Границы и источники истины
- `core-rust/` — **вся симуляция**. `unity-client/` — только FFI, чтение DCRS/DCGM, ввод, отрисовка и HUD; игровых решений в C# быть не должно.
- `docs/FFI.md` — контракт C-ABI, DCRS/DCGM, JSON-команд и гексагональной микросетки. Меняешь `snapshot.rs`/`ffi.rs` → обновляй `SnapshotReader.cs`, `docs/FFI.md` и тесты.
- `docs/NETWORK.md` — проектная сетевая модель; сетевого кода в проекте нет.
- `unity-client/Assets/Scenes/MainScene.unity` генерируется `BuildMainScene.CreateScene`; **не правь вручную** — меняй генератор и пересобирай.
- `data/*.json` — баланс и метаданные (22 файла); `buildable` вычисляется из `upgrade_targets` в `GameData::load`.
- `PROJECT_DOSSIER_RU.txt` — исторический документ ранних этапов, может быть устаревшим. Актуальны README, AGENTS и docs.

## Сборка и проверка
```powershell
# Из корня клона; cargo должен быть в PATH (Rust >= 1.80)
powershell -NoProfile -ExecutionPolicy Bypass -File tools\build.ps1          # cargo test + release DLL → Plugins
powershell -NoProfile -ExecutionPolicy Bypass -File tools\build.ps1 -TestOnly
```
- Unity 6000.7.1f1, `-projectPath <клон>\unity-client`; `BuildMainScene.CreateScene` — генерация сцены/C#; `SmokePlay.Run` — Play-mode smoke (сам выходит, пишет `unity-smoke-report.txt` в корень клона). Подробные batch-команды — в README.
- Данные ищутся в `unity-client/../data` (`GameBootstrap.ResolveDataDirectory`); `dataDirectory` в сцене — относительный `../data`. Абсолютные пути в код не добавлять.
- Git-репозиторий и `origin` настроены (`main`); сгенерированные `core-rust/target`, `unity-client/Library`, `Logs`, `UserSettings`, `*.log` не коммитятся. DLL ядра в `Assets/Plugins/x86_64` коммитится как готовый плагин.
- Локальный fallback `tools/build.ps1` на `D:\PlanetColony\.tools` — только для машины автора; на других машинах используется `cargo` из `PATH`.

## Rust-ядро
- `Planet.sectors` = ровно один `Sector` id=0, `width=160`, `height=120` (19 200 макро-клеток). `Planet.provinces` = 24–30 (по умолчанию 27) связных провинций; `SectorCell.province_id` (0=океан). Поля провинции: owner/contesting_faction_id/control_progress/owner_presence/challenger_presence/cells/neighbors/biome/threat/is_capital.
- `generator.rs`: детерминированная чистая функция `(seed,x,y)`; континент с океанской каймой, климат, хребты, руда у подножия, 9 биомов; провинции — farthest-point seeds + multi-source BFS по проходимому компоненту. Старт: 3 колониста в разных соседних макро-клетках и разных микро-слотах; wood/stone/berries/clay в радиусе 2; столичная провинция без iron/gold.
- **Гексагональная микросетка движения:** каждый макро-гекс — 3×3 малых гексов в аксиальных координатах (9 микро-гексов на макро). `micro_of(cell,mx,my)` возвращает глобальные аксиальные координаты малого гекса; `macro_of_micro` — обратно; `micro_in_macro` → `(mx,my) ∈ [0,3)²`. `Unit.mx/my`, `Unit.micro_path` (глобальные аксиальные микро-координаты, следующий шаг первый), `Unit.render_pos` — непрерывная позиция в offset-координатах макро-сетки.
- `pathfinding.rs`: A* по **6 гекс-направлениям** (аксиальные `DIRS`), эвристика гекс-расстояния, `max_climb`, здания блокируют весь макро-гекс, вода/скалы непроходимы. Транзит может игнорировать занятость юнитов (`ignore_occupancy`), но цель всегда выбирается среди свободных микро-клеток; при отсутствии свободных — ближайший соседний макро-гекс (`goal_adjusted`). BFS fallback по макро-соседям — 6 гекс-направлений.
- `systems/movement.rs`: микро-шаги, `move_progress`, перестройка пути с бюджетом и stagger. **Юниты проходят сквозь друг друга** в пути; при остановке в одной микро-позиции остаётся меньший id, больший отходит в свободную микро-клетку. `do_move_kind` для move/attack_move ставит микро-путь всегда (включая соседнюю макро-клетку).
- `systems/squad.rs`: отряды 2–20 создаёт **только игрок** (`form_squad`); авто-формирования нет. `disband_squad` распускает отряд и очищает `squad_id`.
- `commands.rs`: JSON-команды; `do_gather_group` — групповой сбор: проверка навыка ≥1/требований, до 9 подходов (3×3) к первому ресурсу, излишек ищет тот же ресурс в радиусе 5 гексов от клика, остальные возвращаются к расписанию; груз сбрасывается. `spread_move_destinations` разводит группы по разным макро-клеткам. `set_recipe("")` — «Стоп» с сохранением рецепта/прогресса (`Building.stopped`, `idle_code=6`), непустой рецепт возобновляет.
- `systems/province.rs`: присутствие = юнит 1.0, отряд 1.5, обычное здание 0.5, town_hall 3.0; перевес → контроль +1/240 за тик (240 тиков = день при 10 Гц), потеря → плавный откат; при 1.0 владелец меняется.
- `src/dev_tools.rs` (`dev_tools` feature включён по умолчанию): `dev_reveal_all`, `dev_add_resources`, `dev_spawn_unit`, `dev_spawn_building`.
- `snapshot.rs`: DCRS — мир 160×120, sector_id=0, reserved клетки = province_id, `flags=3`, провинции после залежей. DCGM — 1 world-sector + province table + здания + юниты + маршруты. Юниты: `cell_x/y` — макро; `render_x/y` — offset-координаты (`macro.x + (dq+dr/2)/3`, `macro.y + dr/3`, где `dq,dr ∈ {-1,0,1}` — локальные аксиальные смещения малого гекса); Unity: `OffsetToWorld(cell)+((render-cell)*Sqrt3,0,(render-cell)*1.5)`.
- `ui_state_json`: к `units` добавлены `activity` (человекочитаемое текущее/планируемое действие) и `path` (массив глобальных микро-координат) для dev-оверлея; бинарный DCRS не меняется.
- Инварианты: RNG только `DetRng`, seed+команды+dt детерминированы; залежи 1–3 связных гекса, amount на гекс одинаков; `cliffs` непроходимы при height≥5; forest⇒wood; буферный контракт снапшотов; **48 тестов**, включая `movement_hex_spec`, `gather_group_spec`, `group_move_spec`.

## Unity-клиент
- `Bridge/GameBootstrap.cs`: `ResolveDataDirectory` (относительный `../data` / автопоиск), `WorldToProvinceLocal` с origin DCRS, команды `OrderSelectedAtCell`/`TryBuildAt`; 10 Гц accumulator, пауза, 1x/2x/3x; dev-флаги `DevSpawnOnClick`, `DevInstantBuild`.
- `Bridge/SnapshotReader.cs`: DCRS 160×120, `LocalCell.ProvinceId`, `Local.Provinces`; DCGM 1 sector + province table; `Units` CellX/Y + RenderX/Y.
- `World/HexWorldRenderer.cs`: чанки суши/воды 32×32; `Graphics.DrawMeshInstanced`; `HexMetrics.OuterRadius=1.65`; интерполяция юнитов по `RenderX/RenderY`; `WorldBarBatch` — один меш всех баров; `GroupSelectionOutline` — общий контур группы; `DevUnitGrid` — **малые гекс-кольца** (3×3 на макро) вокруг юнитов, золотые path-линии, TextMesh-подписи действий; `DevLargeGrid` — макро-сетка по всей карте.
- `World/CameraController.cs`: RTS-камера, WASD/стрелки/СКМ/колесо/QE; R/F — поворот призрака; клики/рамка; dev-спавн по ЛКМ при включённом флаге.
- `UI/GameHudController.cs`: HUD, окно стройки из `buildings_meta` (скролл), инспектор/карточка, окна «Расписание», «Отряды» (кнопка «Распустить»), «Технологии», «Звук»; «Стоп»/«Возобновить» у производства; тексты и бары в процентах 1–100.
- `Debug/DevDebugPanel.cs` (`#if UNITY_EDITOR || DARK_COLONY_DEV`, F1): разовые кнопки (спавн под курсором, мгновенная постройка под курсором, +500 ресурсов, туман, HUD, открыть карту) и переключатели: спавн по клику, мгновенная стройка, малая гекс-сетка+пути+подписи, большая сетка.
- `Editor/BuildMainScene.cs`: создаёт сцену, URP/свет/Canvas/компоненты; `boot.dataDirectory="../data"`. `Editor/SmokePlay.cs`: smoke и отчёт в корне клона (`unity-smoke-report.txt`).
- URP 17.7 / uGUI 2.7; `Packages/manifest.json`; сцена генерируется; `ScreenCapture` в batchmode не создаёт скриншот (для визуальной приёмки — Play в Unity).
- Визуал/аудио процедурные; сохранений/сети/лобби нет.
