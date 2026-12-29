# DarkColony — карта для разработчика (единый мир 160×120, 27 провинций)

## Границы
- `core-rust/` — вся симуляция; `unity-client/` — только FFI, чтение DCRS/DCGM, ввод и визуал.
- `docs/FFI.md` — актуальный контракт C-ABI, DCRS/DCGM и микро-сетки. Меняешь `snapshot.rs`/`ffi.rs` → обновляй `SnapshotReader.cs` и тесты.
- `docs/NETWORK.md` — проектная сетевая модель (TCP, токен, привязка к соединению, серверная фильтрация тумана); сетевого кода в проекте пока нет.
- `unity-client/Assets/Scenes/MainScene.unity` генерируется `BuildMainScene.CreateScene`; не правь вручную.

## Команды
```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File D:\DarkColony\tools\build.ps1   # cargo test + release DLL → Plugins
# BuildMainScene.CreateScene и SmokePlay.Run — см. Unity.exe D:\6000.7.1f1\Editor\Unity.exe, -projectPath D:\DarkColony\unity-client, -logFile D:\DarkColony\unity-build.log / unity-smoke.log
```
Git не инициализирован (выбор пользователя). Cargo берётся из `D:\PlanetColony\.tools`.

## Rust-ядро (после переписывания)
- `Planet.sectors` = ровно один `Sector` id=0, `width=160`, `height=120` (19 200 макро-клеток). `Planet.provinces` = 27 связных провинций (id 1..N; 24–30; `world.provinces` в конфиге), у каждой owner/contesting_faction_id/control_progress/owner_presence/challenger_presence/cells/neighbors/biome/threat/is_capital. `SectorCell.province_id` (0=океан).
- `generator.rs`: детерминированная чистая функция `(seed,x,y)`; континент с океанской каймой, климат, хребты, руда у подножия, 9 биомов; провинции — farthest-point seeds + multi-source BFS по проходимому компоненту. Старт: 3 колониста в разных соседних макро-клетках и разных микро-слотах, wood/stone/berries/clay в радиусе 2, столичная провинция без iron/gold.
- Микро-сетка: каждый макро-гекс 3×3 микро-клеток (мир 480×360 микро). `Unit.mx/my`, `Unit.micro_path` (глобальные микро-координаты), `render_pos` — непрерывные world-координаты. `pathfinding.rs` — A* по микро-сетке (8 соседей, без срезания углов, occupancy, max_climb); `systems/movement.rs` — микро-шаги, обход занятых, перестройка пути, `move_progress`. `do_move_kind` для move/attack_move всегда ставит микро-путь (включая соседнюю макро-клетку).
- `systems/province.rs`: присутствие = юнит 1.0, отряд 1.5, обычное здание 0.5, town_hall 3.0; перевес → контроль растёт 1/240 за тик (240 тиков = 1 день при 10 Гц), потеря → плавный откат; при 1.0 владелец меняется.
- `dev_tools` feature включён по умолчанию: `dev_reveal_all`, `dev_add_resources`, `dev_spawn_unit`, `dev_spawn_building`; без feature вырезается. `src/dev_tools.rs`.
- `snapshot.rs`: DCRS — мир 160×120, sector_id=0 (или -1), reserved клетки = province_id, `flags=3`, после залежей province table (`u32 count` + `count×24`). DCGM — 1 world-sector (49 байт + 160×120×6), затем province table, здания, юниты, маршруты. Юниты: cell_x/y = макро, render_x/y = непрерывные offset-координаты (центр макро = целые, смещения 0/±1/3); Unity: `OffsetToWorld(cell)+((render-cell)*Sqrt3,0,(render-cell)*1.5)`.
- Инварианты: RNG только DetRng, seed+команды+dt детерминированы; залежи 1–3 связных гекса, amount на гекс одинаков; `cliffs` непроходимы height≥5; forest⇒wood; snapshot buffer contract; 26 тестов.

## Unity-клиент
- `Bridge/SnapshotReader.cs`: DCRS world 160×120, `LocalCell.ProvinceId`, `Local.Provinces` (24 байта), DCGM 1 sector + province table после клеток; `Units` CellX/Y макро + RenderX/RenderY.
- `Bridge/GameBootstrap.cs`: `WorldToProvinceLocal` учитывает origin DCRS (origin вычисляется из Global), `OrderSelectedAtCell`/`TryBuildAt` переводят мировую клетку в local; Tab не открывает старую 7-секторную карту.
- `World/HexWorldRenderer.cs`: чанки суши и воды 32×32, 160×120; яркие цвета, `RecalculateNormals`, `WaterURP` `_EdgeFade`, непрерывные `RenderX/RenderY`; инстансы через `Graphics.DrawMeshInstanced` (pre-multiply `_worldRoot.localToWorldMatrix`); масштаб мира `HexMetrics.OuterRadius=1.65`; `ColonistAnimator.cs` — процедурные конечности/поза.
- `World/CameraController.cs`: обзор 160×120 (distance ~640, zoom 20..1300, far 2600), зум к колонистам/континенту; raycast `WorldToOffset(..., OuterRadius)`.
- `GlobalMap3DRenderer.cs`: старый 7-секторный diorama больше не используется для нового мира (скрыт); тактический режим Tab реализуется в новом мире.
- `UI/GameHudController.cs`: нижняя панель привязана к низу (anchor 0.5,0; y=12), команды/ростер/журнал; карточка колониста слева (4 полосы, вкладки, 24 кнопки графика), правый инспектор скрывается при карточке; локализация (`intellectual`, `headwear`, `armour`, `female` ...).
- `Debug/DevDebugPanel.cs` под `#if UNITY_EDITOR || DARK_COLONY_DEV`, F1; шесть кнопок; «Открыть всю карту» = reveal + toggle tactical. Компонент добавляется в `BuildMainScene`.
- Smoke: `Assets/Editor/SmokePlay.cs` проверяет готовность, реальный ORDER_MOVE (колонисты сдвигаются), карту; 0 ошибок/0 предупреждений. В batchmode ScreenCapture не работает.
- URP: manifest UTF-8 без BOM; URP 17.7 / uGUI 2.7; URP assets из встроенного шаблона; BuildMainScene настраивает pipeline, свет (солнце 1.8, ambient ~0.65), ACES + PostExposure 0.4, сцену.
