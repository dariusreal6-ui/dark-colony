# DarkColony

Прототип колонии-стратегии: детерминированная симуляция на **Rust** (`dark_colony_core`) + клиент на **Unity 6 (URP)**. Вся логика мира, приказов, добычи, стройки, расписаний, отрядов и боя живёт в Rust; Unity отвечает только за FFI, ввод, отрисовку и HUD.

## Быстрый старт для стороннего разработчика

### Что понадобится

- Windows 10/11 и PowerShell 5.1+;
- **Rust 1.80+** (`cargo`, `rustc`) — [rustup.rs](https://rustup.rs/);
- **Unity 6000.7.1f1** с установленным URP 17.7 / uGUI 2.7 (пакеты подтягиваются из `unity-client/Packages/manifest.json`); подойдёт Unity Hub;
- Git.

Внешние ассеты, шрифты и платные пакеты не используются: модели, звук и UI процедурные.

### 1. Клонировать и собрать ядро

```powershell
git clone https://github.com/dariusreal6-ui/dark-colony.git
cd dark-colony
powershell -NoProfile -ExecutionPolicy Bypass -File tools\build.ps1
```

Скрипт запускает `cargo test`, собирает release-DLL и копирует её в `unity-client/Assets/Plugins/x86_64/dark_colony_core.dll`. Если `cargo` не в `PATH`, добавьте `%USERPROFILE%\.cargo\bin` или установите Rust заново. Только тесты: `tools\build.ps1 -TestOnly`.

### 2. Открыть Unity-клиент

1. Unity Hub → **Add → Add project from disk** → папка `unity-client` из клона.
2. Открыть редактором **Unity 6000.7.1f1**.
3. Открыть `Assets/Scenes/MainScene.unity` и нажать **Play**.

Каталог данных по умолчанию — `../data` относительно `unity-client` (то есть `<клон>/data`). `GameBootstrap.ResolveDataDirectory` также ищет `<клон>/data` автоматически, поэтому проект работает из любой папки. Переопределить путь можно в `GameRoot → GameBootstrap → Data Directory` (сцена генерируется скриптом, поэтому лучше менять `BuildMainScene.cs`).

`Assets/Scenes/MainScene.unity` генерируется `DarkColony.EditorTools.BuildMainScene.CreateScene`; **не редактируйте сцену вручную** — правьте `BuildMainScene.cs` и пересобирайте.

### 3. Сборка сцены и smoke-тест (batchmode)

Подставьте свой путь к Unity и корень клона:

```powershell
$root  = (Get-Location).Path
$unity = 'C:\Program Files\Unity\Hub\Editor\6000.7.1f1\Editor\Unity.exe'

# Пересобрать MainScene и скомпилировать C#
Start-Process -Wait -FilePath $unity -ArgumentList @(
  '-batchmode','-quit','-force-d3d11',
  '-projectPath', (Join-Path $root 'unity-client'),
  '-executeMethod','DarkColony.EditorTools.BuildMainScene.CreateScene',
  '-logFile', (Join-Path $root 'unity-build.log'))

# Play-mode smoke; редактор сам выходит через несколько секунд
Start-Process -Wait -FilePath $unity -ArgumentList @(
  '-batchmode','-force-d3d11',
  '-projectPath', (Join-Path $root 'unity-client'),
  '-executeMethod','DarkColony.EditorTools.SmokePlay.Run',
  '-logFile', (Join-Path $root 'unity-smoke.log'))
Get-Content (Join-Path $root 'unity-smoke-report.txt')
```

Ожидаемый отчёт: `errors=0 warnings=0`, `ready=True`, `moved=True`. Отчёт и `unity-smoke.png` создаются в корне клона, логи — там же. Для интерактивной визуальной проверки просто нажмите Play в Unity. Опционально передавайте `-force-d3d11` и при обычном запуске редактора.

## Управление

- **WASD / стрелки**, **СКМ + перетаскивание** — панорама; **колесо** — зум; **Q/E** — вращение камеры.
- **ЛКМ** — выбрать колониста / здание / залежь; **Shift+ЛКМ** — добавить/убрать; **ЛКМ рамкой** — выделить колонистов.
- **ПКМ** — умный приказ: по клетке с ресурсом `gather`, иначе `move`; при активном призраке постройки — отмена.
- **R / F** — повернуть призрак постройки; **Esc** — отменить призрак/выделение.
- **Alt** — контуры рудных залежей; призрак стройки зелёный/красный по проходимости и занятости.
- **Tab** — тактический режим провинций в текущем мире; повторный Tab возвращает обычный вид.
- **Space** — пауза; **1 / 2 / 3** — скорость 1x/2x/3x.
- **F1** — DEV TOOL: разовый спавн/постройка, +500 ресурсов, туман, скрытие HUD, открыть карту, а также переключатели:
  - спавн колонистов по клику ЛКМ;
  - мгновенная стройка;
  - гексагональная микросетка движения вокруг юнитов + золотые линии пути + подпись действия над каждым колонистом;
  - большая гекс-сетка по всей проходимой карте.
- **Отряды**: игрок выделяет 2–20 колонистов и формирует отряд вручную; авто-формирования нет. В окне «Отряды» есть «Выбрать», «Стоп», «Держать», «На карту →», «Распустить».
- **Стройка**: выбор здания в окне «Строительство» (данные из `data/buildings.json`), призрак с вращением, заказ/отмена недопостроенного здания; у производства — «Стоп» ↔ «Возобновить» с сохранением рецепта и прогресса.
- HUD: ресурсы, время, «Строительство», «Технологии», «Расписание» (24 часа + приоритеты), «Отряды», «Звук»; карточка колониста и инспектор.

## Архитектура

```text
<клон>/
├─ core-rust/                  Rust-ядро: world, generator, commands, pathfinding, systems/*
│  ├─ src/                     вся симуляция; FFI — ffi.rs, снапшоты — snapshot.rs
│  └─ tests/                   интеграционные тесты (48 тестов)
├─ data/                       22 JSON-файла баланса и метаданных
├─ docs/FFI.md                 C-ABI, DCRS/DCGM, JSON-команды, микро-сетка
├─ docs/NETWORK.md             проектная сетевая модель (сеть не реализована)
├─ tools/build.ps1             cargo test + release DLL → Unity Plugins
├─ unity-client/               Unity 6000.7.1f1 / URP-клиент
│  ├─ Assets/Editor/           BuildMainScene, SmokePlay
│  ├─ Assets/Scripts/Bridge/   NativeCore, SnapshotReader, GameBootstrap, команды
│  ├─ Assets/Scripts/World/    HexWorldRenderer, CameraController, бары, выделение
│  ├─ Assets/Scripts/UI/       GameHudController, AudioManager
│  ├─ Assets/Scripts/Debug/    DevDebugPanel (F1)
│  ├─ Assets/Shaders/          URP-шейдеры (ColonyLit, WaterURP, CloudFog, WorldBar, …)
│  ├─ Assets/Scenes/           MainScene.unity (генерируется)
│  └─ Assets/Plugins/x86_64/   dark_colony_core.dll (результат build.ps1)
├─ AGENTS.md                   краткая карта кода и инвариантов для разработчика/агента
├─ PROJECT_DOSSIER_RU.txt      исторический досье ранних этапов (может быть устаревшим)
└─ README.md
```

### Что важно знать перед изменениями

- **Логика — только в Rust.** Unity не должен принимать игровых решений: он отправляет JSON-команды и читает снапшоты.
- **Сетка мира:** 160×120 макро-гексов (odd-r offset). Движение юнитов идёт по **гексагональной микросетке**: каждый макро-гекс — 3×3 малых гексов в аксиальных координатах (9 на макро). A* — 6 направлений, учитывает высоту, здания и воду; юниты в пути проходят сквозь друг друга, но конечная микро-клетка выбирается свободной (и конфликт остановки разводится по id).
- **Детерминизм:** только `DetRng`, seed + команды + dt; `state_hash` — FNV-1a-64 ядра. Не используйте `HashMap`/`rand`/время в логике.
- **Снапшоты:** бинарный контракт DCRS/DCGM описан в `docs/FFI.md`. При изменении `snapshot.rs`/`ffi.rs` обновляйте `SnapshotReader.cs`, `docs/FFI.md` и тесты. UI-состояние (`ui_state_json`) — аддитивный JSON для HUD; в `units` есть `activity` и `path` для dev-оверлея.
- **Здания и рецепты** определяются `data/buildings.json` / `data/recipes.json`. `buildable` вычисляется в `GameData::load` как отсутствие в `upgrade_targets`; новые типы попадают в окно стройки автоматически, для уникальной 3D-модели нужен `switch` в рендерере (есть общий fallback).
- **Сцена** генерируется `BuildMainScene.cs`; после изменения сцены/компонентов запускайте `CreateScene`.
- `build.ps1` по умолчанию использует `cargo` из `PATH`; на рабочей машине автора есть fallback на портативный toolchain в `D:\PlanetColony\.tools` (в клоне на другой машине он не нужен).

## Проверка и текущий статус

- `cargo test` — **48 тестов**, 0 провалов, 0 предупреждений (сборка `tools\build.ps1`).
- `BuildMainScene.CreateScene` — компиляция C# без ошибок/предупреждений, сцена пересобирается.
- `SmokePlay.Run` — `errors=0 warnings=0`, `ready=True`, `moved=True`; проверяет загрузку мира, приказ движения, смену тактического режима.
- Визуально проверены: гексагональная микросетка, пути, подписи действий, выделение, призрак стройки, бары, DEV-панель, мгновенная стройка.
- **Не реализовано:** сохранения/загрузки, сеть и лобби, серверная авторитация, полноценный баланс/кампания. `send_resources` / `set_alliance` возвращают штатные `*_not_implemented`; проектная модель сети — в `docs/NETWORK.md`.
- Бой использует до 10 активных бойцов отряда, остальные — резерв (лимит отряда 2–20); это существующая механика.
- Визуал/аудио — процедурные заглушки; их можно заменить без изменения логики и FFI.
- `PROJECT_DOSSIER_RU.txt` — исторический документ, не источник истины; актуальные сведения — в этом README, `AGENTS.md` и `docs/FFI.md`.
- Лицензия в репозитории не задана. Если планируется публичное использование и вклад сторонних разработчиков, добавьте выбранную лицензию (например, MIT) отдельным файлом `LICENSE`.

## Лицензия и контакты

Репозиторий: <https://github.com/dariusreal6-ui/dark-colony>. Вопросы по коду и задачам — через Issues/PR в репозитории.
