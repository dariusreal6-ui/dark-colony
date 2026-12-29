# DarkColony — Этапы 1–2: Rust-ядро + Unity URP клиент

Детерминированная симуляция игры живёт в чистом Rust-крейте **`dark_colony_core`** (`cdylib` + `rlib`, C-ABI для Unity). Графический клиент — **Unity 6 (6000.7.1f1), URP 17.7, uGUI**, без сторонних пакетов и без GDScript.

## Быстрый старт в Unity Hub

1. Unity Hub → **Add → Add project from disk** → `D:\DarkColony\unity-client`.
2. Открыть редактором, установленным на этой машине: `D:\6000.7.1f1\Editor\Unity.exe` (Unity 6000.7.1f1).
3. В Project открыть `Assets/Scenes/MainScene.unity` и нажать **Play**.
4. Мир создаётся с seed `20261225`; каталог данных по умолчанию — `D:\DarkColony\data` (меняется в `GameRoot → GameBootstrap → Data Directory`).
5. Если открыть сцену не удалось, выполнить `DarkColony → Build Main Scene` в меню Unity или batch-команду ниже.

## Структура

```text
D:\DarkColony\
├─ AGENTS.md / README.md / docs\FFI.md / docs\NETWORK.md (проект сети, не реализовано)
├─ data\                              22 JSON-файла баланса
├─ core-rust\                         Rust-ядро, 26 тестов, release DLL
├─ tools\build.ps1                    cargo test + cargo build --release + копирование DLL
└─ unity-client\
   ├─ Assets\
   │  ├─ Editor\
   │  │  ├─ BuildMainScene.cs         создание MainScene, URP, света, ACES+Bloom, Canvas, компонентов
   │  │  └─ SmokePlay.cs              batch Play-mode smoke (единый мир, приказ, тактический Tab, отчёт)
   │  ├─ Scripts\
   │  │  ├─ Bridge\
   │  │  │  ├─ NativeCore.cs          DllImport, SafeHandle, zero-alloc чтение DCRS/DCGM
   │  │  │  ├─ SnapshotReader.cs      offset-парсеры и переиспользуемые DTO
   │  │  │  ├─ GameBootstrap.cs       10 Гц accumulator, пауза, 1x/2x/3x, alpha, команды
   │  │  │  ├─ CommandJson.cs / MiniJson.cs
   │  │  ├─ World\
   │  │  │  ├─ HexWorldRenderer.cs    SmoothLand, вода, туман, GPU Instancing, подсветка/призрак
   │  │  │  ├─ CameraController.cs    RTS-камера, ЛКМ/рамка, ПКМ-приказы, пикинг секторов
   │  │  │  ├─ HexMetrics.cs / MeshFactory.cs
   │  │  ├─ GlobalMap\
   │  │  │  └─ GlobalMap3DRenderer.cs старая 7-секторная диорама; в MainScene не создаётся
   │  │  └─ UI\
   │  │     ├─ GameHudController.cs   ресурсы, время, инспектор, окна, стратегические вкладки
   │  │     └─ AudioManager.cs        пулы Music/Ambient/SFX, громкость, процедурные заглушки
   │  ├─ Shaders\
   │  │  ├─ ColonyLit.shader           URP-свет + emission + GPU Instancing (доп. к двум требуемым)
   │  │  ├─ WaterURP.shader            мелководье→океан, depth-пена, блики
   │  │  ├─ CloudFog.shader            двухслойный шумовой туман по маске видимости
   │  │  └─ AdditiveLineURP.shader     светящиеся кольца/линии маршрутов
   │  ├─ Settings\                    URP pipeline/renderer/volume из встроенного шаблона + правки Editor-скрипта
   │  ├─ Scenes\MainScene.unity        сгенерирована BuildMainScene
   │  └─ Plugins\x86_64\dark_colony_core.dll
   ├─ Packages\manifest.json           URP 17.7.0, uGUI 2.7.0, встроенные модули
   ├─ ProjectSettings\ / UserSettings\ / Library\
   └─ Logs\
```

## Управление

- **WASD / стрелки** — панорама, **СКМ + перетаскивание** — панорама, **колесо** — плавный зум, **Q/E** — вращение камеры.
- **ЛКМ** — выбрать колониста/здание/залежь; **Shift+ЛКМ** — добавить/убрать; **ЛКМ рамкой** — выделить колонистов.
- **ПКМ** — умный приказ: по клетке с ресурсом `gather`, по остальным `move`; при активном призраке постройки — отмена.
- **F** — повернуть призрак постройки на 60°, **Esc** — отменить призрак/выделение.
- **Alt** — светящиеся контуры рудных залежей; призрак стройки зелёный/красный по проходимости и занятости.
- **Tab** — тактический режим провинций в текущем едином 3D-мире: `HexWorldRenderer` включает полупрозрачную окраску провинций, границы и подписи; повторный Tab возвращает живой мир. `GlobalMap3DRenderer` со старой 7-секторной диорамой в `MainScene` не создаётся, поэтому старые действия «клик по сектору / двойной клик / отправка в сектор» через эту карту в новом мире недоступны.
- **Space** — пауза, **1 / 2 / 3** — скорость 1x/2x/3x.
- HUD: ресурсная лента, время, «Строительство», «Технологии», «Расписание» (часы + приоритеты), «Отряды», «Звук». На карте — вкладки «Колонии», «Логистика», «Дипломатия».

## Симуляция и FFI

Ядро экспортирует `dc_world_create`, `dc_world_destroy`, `dc_enqueue_command_json`, `dc_tick`, `dc_get_render_snapshot` (`DCRS`), `dc_get_global_map_snapshot` (`DCGM`), `dc_get_query_actions_json`, `dc_get_last_result_json`, `dc_get_ui_state_json` (аддитивный helper для HUD), `dc_world_tick`, `dc_world_seed`, `dc_state_hash`, `dc_last_error`, `dc_api_version` (`0x00010001`).

- Снапшоты: packed little-endian, заголовок 48 байт; буферный контракт `out=null, cap=0` → required, при нехватке буфер не изменяется. `NativeCore` читает их в переиспользуемые `byte[]`, `SnapshotReader` — в переиспользуемые массивы/списки (steady state без новых managed-аллокаций).
- Команды принимают JSON (`type`, `player`, `unit_ids`, `target_cell`, `target_id`, `params`). `GameBootstrap` ставит их в очередь ядра; исполнение — на `tick + input_delay`.
- `GameBootstrap.Update`: accumulator `dt * Speed`, фиксированный шаг `0.1 с`, максимум 5 тиков/кадр, `alpha = accumulator / fixedDelta`; при паузе alpha=0. `HexWorldRenderer` интерполирует мировую позицию и угол юнитов между прошлым и текущим снапшотом.
- Детали раскладки и UI-JSON — в [docs/FFI.md](docs/FFI.md).

## Сборка и проверка

Rust-ядро и копирование DLL (портативный Cargo на этой машине):

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File D:\DarkColony\tools\build.ps1
```

Компиляция C# и генерация сцены (batchmode):

```powershell
Start-Process -Wait -FilePath 'D:\6000.7.1f1\Editor\Unity.exe' -ArgumentList @(
  '-batchmode','-quit','-projectPath','D:\DarkColony\unity-client',
  '-executeMethod','DarkColony.EditorTools.BuildMainScene.CreateScene',
  '-logFile','D:\DarkColony\unity-build.log')
```

Play-mode smoke (без `-quit`; Editor-скрипт сам выходит через несколько секунд):

```powershell
Start-Process -Wait -FilePath 'D:\6000.7.1f1\Editor\Unity.exe' -ArgumentList @(
  '-batchmode','-projectPath','D:\DarkColony\unity-client',
  '-executeMethod','DarkColony.EditorTools.SmokePlay.Run',
  '-logFile','D:\DarkColony\unity-smoke.log')
Get-Content D:\DarkColony\unity-smoke-report.txt
```

Последний smoke (29.12.2026, после исправления высот и ожидания проверки по тикам): `ready=True`, `mapView=False`, `sector=0`, `tick≈103–104`, `units=3`, `moved=True`, `errors=0`, `warnings=0`. GroundAudit в этом же Play-прогоне: у колониста `terrainY=0.351`, `bodyBottomY=0.351`, `gap=0.000`; у дерева `terrainY=0.410`, `meshBottomY=0.410`, `gap=0.000`. Unity 6 batchmode пишет в лог внутреннее исключение `UnityEditor.Search.SearchDatabase` на старте — оно не относится к проекту и отфильтровано в отчёте.

## Статус и границы

- **Rust:** `cargo test` — 26 тестов пройдено, 0 провалено, 0 предупреждений (подтверждено чистым прогоном с `RUSTFLAGS=-D warnings`); release `dark_colony_core.dll` собран и проверен через ctypes. Симуляция детерминирована, но `state_hash` — собственная FNV-1a-64 свёртка Rust-ядра (не побитово равна старому GDScript).
- **Unity:** C# компилируется без ошибок и предупреждений; `MainScene` создаётся Editor-скриптом; Play-mode smoke подтверждает инициализацию, тик, реальный приказ движения и переключение тактического режима без исключений проекта.
- Визуал/аудио — процедурные заглушки без внешних ассетов: меши из `MeshFactory`, музыка/эмбиент/SFX генерируются в `AudioManager`. Их можно заменить авторскими моделями/клипами без изменения логики и API.
- Сохранения, сеть и лобби не реализованы; `send_resources`/`set_alliance` по-прежнему возвращают штатные `*_not_implemented`. Проектная сетевая модель (ещё не протокол реализации) описана в [docs/NETWORK.md](docs/NETWORK.md).
- Скриншот `ScreenCapture` в batchmode не создаётся (графический вывод в batch-режиме недоступен); для визуальной приёмки нужно один раз нажать Play в Unity Hub.
