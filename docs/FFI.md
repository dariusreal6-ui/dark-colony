# DarkColony C-ABI и бинарные снапшоты (v1, единый мир 160×120)

Все целые — little-endian. Структуры упакованы последовательно, **без выравнивания и padding**. Строки таблиц: `u16 length` + UTF-8 байты. `f32` — IEEE-754 binary32. Версия в заголовке — `u16 = 1`, `header_size = 48`.

Мир — **один** сектор-сетка 160×120 макро-гексов (`sector_id = 0`, 19200 клеток), внутри которого
нарезаны 24–30 (по умолчанию 27) номинальных провинций. Каждый макро-гекс разбит на гексагональную
микро-сетку 3×3 (9 малых гексов), по которой реально ходят юниты. Старой 7-секторной модели и `TRAVEL` между
секторами больше нет: `travel` — это приказ идти в `target_cell` того же мира.

## Функции

```c
uint32_t dc_api_version(void);                         // 0x00010001
WorldHandle* dc_world_create(uint64_t seed, const char* data_dir_utf8);
void dc_world_destroy(WorldHandle*);
bool dc_enqueue_command_json(WorldHandle*, const char* command_json_utf8);
uint64_t dc_tick(WorldHandle*, uint32_t steps);        // state_hash после steps
size_t dc_get_render_snapshot(WorldHandle*, int32_t sector_id, uint8_t* out, size_t cap); // sector_id = 0 (или -1)
size_t dc_get_global_map_snapshot(WorldHandle*, uint8_t* out, size_t cap);
size_t dc_get_query_actions_json(WorldHandle*, uint32_t player, uint32_t sector, uint8_t* out, size_t cap);
size_t dc_get_ui_state_json(WorldHandle*, uint32_t player, uint32_t sector, uint8_t* out, size_t cap);
size_t dc_get_last_result_json(const WorldHandle*, uint8_t* out, size_t cap);
uint64_t dc_world_tick(const WorldHandle*);
uint64_t dc_world_seed(const WorldHandle*);
uint64_t dc_state_hash(const WorldHandle*);
const char* dc_last_error(void);                        // потокобезопасно (thread_local), UTF-8
```

### Правила вызова

- `data_dir_utf8` указывает на каталог с 22 JSON (в клоне это `<корень>/data`; Unity-клиент по умолчанию передаёт `../data` относительно `unity-client` и умеет сам находить `<корень>/data`). `dc_world_create` возвращает `NULL` при ошибке загрузки/валидации; текст ошибки — `dc_last_error()`.
- `dc_enqueue_command_json(ptr, text) == false` при `NULL`, невалидном UTF-8/JSON или отсутствии `type`. Валидная команда не исполняется мгновенно: она попадает в очередь и получает `execute_tick = tick + input_delay` (по умолчанию 2), если он не передан явно. Результат доступен через `dc_get_last_result_json`; форма: `{"type","player","ok","reason",...}`.
- `dc_tick(ptr, 0)` не продвигает симуляцию и возвращает текущий hash. `dc_tick` игнорирует `world.clock` (пауза/скорость — ответственность хоста); `time_control` меняет только `world.clock`, который входит в hash.
- Все `get_*` с буфером: если `out == NULL` или `cap < required`, возвращается `required`, буфер **не изменяется**. Если `cap >= required` — записывается ровно `required` байт, возвращается `required`. Нулевой возврат означает ошибку (`dc_get_render_snapshot` принимает только `sector_id = 0` и legacy-алиас `-1`; любой другой id — ошибка; `NULL` handle/panic); причина — в `dc_last_error()`.
- Полученные буферы принадлежат вызывающему. Внутренние аллокации Rust наружу не возвращаются.
- `dc_world_destroy(NULL)` и `dc_tick(NULL, n)` безопасны. Указатель после destroy использовать нельзя.

### `dc_get_ui_state_json` (аддитивный helper Этапа 2)

Сериализует компактный UTF-8 JSON для uGUI/HUD: `tick`, `hash`, `player`, `sector_id`, `day`, `hour`, `ticks_per_day`, `tick_rate`, `clock`, `stock` (суммарно по складам игрока), `colonies` (все поселения: id/owner/sector/name/stage/population/fertility/cell/stock/faction), `buildings` (сектор 0: id/type_id/complete/work_done/work_required/recipe_id/recipe_progress/idle_reason/storage и др.), `units` (сектор 0: имя, пол, возраст, HP, сытость, радость, усталость, приказ, навыки, экипировка, приоритеты, расписание), `squads`, `research` (queue/active/progress/techs), `resources_meta`, `buildings_meta`, `techs_meta`. `sector_id` в вызове — `0` (или `u32::MAX` = «весь мир»). Контракт буфера тот же (`out=NULL, cap=0` → required). Функция не заменяет бинарные снапшоты: они остаются единственным контрактом отрисовки. `dc_get_query_actions_json` по-прежнему возвращает список доступных действий для UI.

## JSON команды

```json
{
  "type": "move",
  "player": 1,
  "unit_ids": [1, 2],
  "target_cell": [8, 7],
  "target_id": 0,
  "target_type": "",
  "params": {},
  "execute_tick": 2,
  "seq": 1
}
```

`player` можно передать как `player_id`, `unit_ids` — как `units`. Поля `issued_tick`, `execute_tick`, `seq` необязательны. `params` — объект; ключи, не входящие в ядро команды, копируются из корня JSON в `params` (удобно для плоских сообщений). `target_cell` — массив из двух целых. Поддерживаемые `type` и параметры:

| type | params / target |
|---|---|
| `move`, `attack_move`, `gather`, `hunt` | `unit_ids`, `target_cell`, `append:bool` |
| `stop` | `unit_ids` |
| `patrol` | `unit_ids`, `points:[[x,y],...]` |
| `attack` | `unit_ids`, `target_id` (id вражеского юнита) |
| `hold_position` | `unit_ids` |
| `build` | `unit_ids` (строители), `target_cell`, `colony_id`, `type_id`, `rotation_step:0..5` |
| `assign_build` | `unit_ids`, `building_id` (или `target_id`) |
| `upgrade_building` | `building_id` (или `target_id`), `unit_ids` |
| `upgrade_colony` | `colony_id`, `unit_ids` |
| `found_colony` | `unit_ids[0]` стоит на `target_cell`; сектор без колонии |
| `set_recipe` | `building_id`, `recipe_id` (`""` — остановить), `unit_ids` |
| `odd_job` | `unit_ids`, `job_id` (`odd_carry`/`odd_clean`) |
| `teach` | `teacher_id`, `student_id`, `skill` (или авто-выбор) |
| `equip_item` / `unequip_item` | `unit_id` (или первый `unit_ids`), `item_id` / `slot` |
| `start_research` | `tech_id` (синоним типа: `research`) |
| `cancel_research` / `remove_research` | `tech_id` |
| `move_research` | `tech_id`, `delta` или `direction:"up"|"down"` |
| `found_settlement` | `sector_id` = 0 (или не задан), опционально `target_cell` (не ближе `min_sector_hops*5` гексов от домашней колонии), `unit_ids` |
| `destroy_settlement`, `rename_settlement`, `loot_settlement`, `invade_settlement` | `colony_id` или `sector_id` (или `target_id`); для rename — `name`; для invade — `unit_ids` |
| `explore` | `sector_id` |
| `set_priority` | `unit_id`, `work_type`, `priority` (0..4; синоним `value`) |
| `set_schedule` | `unit_id`, `day_kind:"weekday"|"weekend"`, `hour:0..23`, `block` |
| `set_weekly_block` | `unit_id`, `week_day`/`day_index:0..6`, `hour`, `block` |
| `travel` | `unit_ids`, `params.target_cell:[x,y]`, `params.sector_id` = 0 или не задан (другой сектор → `no sector`), опционально `after` (JSON-команда после прибытия). В едином мире это приказ идти в `target_cell` |
| `form_squad` | `unit_ids` (2..20), опционально `name` |
| `disband_squad`, `squad_move`, `squad_attack_move`, `squad_attack`, `squad_stop`, `squad_hold` | `params.squad_id`; для move/attack_move — `target_cell`; для attack — `target_unit_id` |
| `dismantle_building`, `move_building` | `building_id`; для move — `target_cell` |
| `time_control` | `action:"pause"|"resume"|"toggle_pause"|"set_speed"|"speed_up"|"speed_down"`, для set_speed — `speed` |
| `send_resources`, `set_alliance` | штатный отказ: `logistics_not_implemented` / `alliances_not_implemented` |

Команды с `unit_ids` проверяют, что все юниты существуют и принадлежат `player` (иначе `not_owner`/`no unit`). Ошибка валидации возвращает `ok:false, reason:"..."` и не меняет мир.

`move`/`attack_move` **всегда** ставят микро-путь через A* по гексагональной микросетке, в том числе на
соседнюю макро-клетку. `gather`/`hunt`/`build`/`produce`, как и раньше, могут работать с текущей или
соседней макро-клетки без предварительного перехода.

## Гексагональная 3×3 микро-сетка и единый мир

- **Мир**: `data/config.json → world = {width:160, height:120, provinces:27}`. `WorldState::planet.sectors`
  содержит ровно один `Sector` с `id = 0`; `width×height = 19200` макро-гексов (offset-сетка odd-r, как в
  `HexMetrics`). `Planet.provinces` — таблица провинций (id 1..N, 24–30 штук), каждая провинция — связное
  множество проходимых клеток; все провинции связаны графом соседства; `cells[].province_id = 0` только у
  океана/незаселённых островов.
- **Микро-сетка**: макро-гекс `(x,y)` — это блок 3×3 малых гексов в аксиальных координатах. Локальные
  `(mx,my) ∈ [0,3)²` задают аксиальное смещение `(dq,dr) = (mx-1, my-1)`. Если `(Q,R)` — аксиальные
  координаты макро-гекса (`offset_to_axial`), глобальная аксиальная микро-координата равна
  `(3*Q+dq, 3*R+dr)`; `macro_of_micro(m)` восстанавливает макро-гекс по `Q=(m.x+1).div_euclid(3)`,
  `R=(m.y+1).div_euclid(3)`. Центр макро-гекса — микро `(1,1)`. Пространство глобальных микро-координат
  аксиальное (не прямоугольное); для индексации используется `micro_dims`/`micro_index`.
- **Юнит**: `Unit.cell` (макро), `Unit.mx/my` (микро внутри макро), `Unit.micro_path` — A*-путь по глобальным
  аксиальным микро-клеткам (следующий шаг первый), `Unit.move_progress` — прогресс внутри микро-шага `[0,1]`.
  За один тик юнит проходит `speed * terrain.move_cost_mult * dt * 3` микро-шагов (1 микро-шаг = 1/3 макро).
- **A*** (`pathfinding.rs`): поиск по гексагональной микросетке с **6 направлениями** (`DIRS`), эвристика —
  гекс-расстояние, учитываются высота (`max_climb`), вода/скалы и здания (макро-гекс со зданием заблокирован
  целиком). Диагональных шагов и отдельного срезания углов нет (у гекса их нет). Транзит может игнорировать
  занятость юнитов (`ignore_occupancy=true` в движении): **юниты при ходьбе проходят сквозь друг друга**.
  Конечная микро-клетка всегда выбирается среди **свободных** (не занятых другими юнитами) клеток целевого
  макро-гекса; если таких нет — берётся ближайший соседний макро-гекс по 6 направлениям
  (`goal_adjusted=true`), для `move`/`attack_move`/`travel` приказ считается выполненным по прибытии.
- **Остановка без совпадения позиций**: цель не ставится на занятую микро-клетку. Если два юнита всё же
  оказались в одной микро-позиции при остановке, остаётся юнит с меньшим id, а больший отходит в свободную
  микро-клетку того же макро-гекса (или соседнего). Несколько юнитов могут стоять в одном макро-гексе, но
  в разных микро-гексах. При движении юниты могут временно совпадать в одной микро-клетке.
- **Непрерывные координаты**: для локального аксиального смещения `(dq,dr)` центр малого гекса в
  offset-координатах макро-сетки: `render_x = cell_x + (dq + dr/2)/3`, `render_y = cell_y + dr/3`.
  В DCRS это `render_x/render_y`; при движении они линейно интерполируются от текущей микро-клетки к
  следующей по `move_progress`.
  Позиция в Unity: `HexMetrics.OffsetToWorld(cell_x, cell_y) + ((render_x-cell_x)*Sqrt3, 0, (render_y-cell_y)*1.5)`.
  Дробный `render_y` в `OffsetToWorld` передавать нельзя (ломается parity строк).

## Коды перечислений

### terrain_code (ячейка)

| code | terrain | code | terrain |
|---:|---|---:|---|
| 0 | water | 4 | hills |
| 1 | lowland | 5 | mountain |
| 2 | land | 6 | cliffs |
| 3 | forest | 7 | rock_peaks |
| 255 | неизвестно | | |

`height` — из `terrain.json`. `passable` — 0/1. `surface_stone` — 0/1.

### order_code (u16 в unit-записи)

| code | order | code | order | code | order |
|---:|---|---:|---|---:|---|
| 0 | `""` (none) | 7 | `teach` | 14 | `mine` |
| 1 | `gather` | 8 | `produce` | 15 | `haul` |
| 2 | `build` | 9 | `odd_job` | 16 | `carry` |
| 3 | `move` | 10 | `attack` | 17 | `forage_haul` |
| 4 | `attack_move` | 11 | `sleep` | 18 | `hunt` |
| 5 | `hold` | 12 | `rest` | 19 | `hunt_haul` |
| 6 | `eat` | 13 | `travel` | 255 | неизвестно |

### anim_state (u8, вычисляется из состояния)

`0` idle, `1` moving, `2` gathering, `3` building, `4` producing, `6` sleeping, `7` resting, `8` eating, `9` in combat, `10` dead, `11` hauling, `12` mining, `13` teaching. `5` зарезервирован.

### unit.flags (u8)

`bit0` in_combat, `bit1` auto_order, `bit2` forced_sleep, `bit3` is_moving (path не пуст), `bit4` order не пуст. `heading_deg` — `0..359`, направление на `next_cell` (0, если не движется). `next_x/next_y` равны текущей клетке, если пути нет. `render_x/render_y` — линейная интерполяция `cell → next` по `move_progress`, зажатому в `[0,1]`.

### building.idle_code (u8)

`0` "", `1` `no recipe`, `2` `tech required`, `3` `no worker`, `4` `no input`, `5` `stock full`, `255` иное.

### Таблицы кодов

- **resource_code**: 1..N — индекс ключа в отсортированном (`BTreeMap`) списке `data/resources.json`; 0 — пусто/нет. Порядок совпадает с таблицей ресурсов в начале снапшота.
- **building type code**: 1..N — индекс ключа в отсортированном `data/buildings.json`; таблица типов идёт в глобальном снапшоте после таблицы ресурсов.
- **recipe_code**: 1..N — индекс ключа в отсортированном `data/recipes.json`; 0 — рецепт не задан.
- **biome_code**: 0..8 — индекс ключа в отсортированном `data/biomes.json`. Таблицы названий биомов в снапшоте нет (она статична и известна клиенту).

## 1. Мировой рендер-снапшот — `DCRS`

`dc_get_render_snapshot(handle, sector_id, out, cap)`. Возвращает **весь мир** 160×120 за один вызов;
`sector_id` = `0` (единственный мировой сектор); `-1` принимается как legacy-алиас и даёт тот же буфер.
Любой другой `sector_id` → 0 и `dc_last_error() = "unknown sector ..."`.

### Заголовок (48 байт)

| offset | size | field |
|---:|---:|---|
| 0 | 4 | magic `"DCRS"` (ASCII) |
| 4 | 2 | version = 1 |
| 6 | 2 | header_size = 48 |
| 8 | 8 | tick u64 |
| 16 | 4 | sector_id i32 = 0 (мировой сектор) |
| 20 | 2 | width u16 |
| 22 | 2 | height u16 |
| 24 | 4 | cell_count u32 = width × height |
| 28 | 4 | unit_count u32 |
| 32 | 4 | building_count u32 |
| 36 | 4 | deposit_count u32 |
| 40 | 2 | resource_table_count u16 |
| 42 | 2 | fog_player u16 = 1 |
| 44 | 4 | flags u32 = 3 (bit0 = таблица провинций, bit1 = мировой снапшот) |

### Таблица ресурсов

Сразу после заголовка: `resource_table_count` строк (`u16 len + bytes`). Код ресурса = позиция + 1.

### Клетки (`cell_count × 32` байта, row-major `y * width + x`)

| offset | size | field |
|---:|---:|---|
| 0 | 1 | terrain_code u8 |
| 1 | 1 | height u8 |
| 2 | 1 | passable u8 (0/1) |
| 3 | 1 | flags u8 |
| 4 | 2 | resource_code u16 (0 = нет) |
| 6 | 1 | deposit_size u8 |
| 7 | 1 | surface_stone u8 |
| 8 | 4 | resource.amount f32 |
| 12 | 4 | resource.max_amount f32 |
| 16 | 4 | resource.weight f32 |
| 20 | 4 | deposit_id u32 |
| 24 | 4 | building_id u32 (0 = нет здания) |
| 28 | 2 | unit_count u16 |
| 30 | 1 | fog_mask u8 |
| 31 | 1 | reserved u8 = `province_id` (1..N; 0 = океан / незаселённый остров) |

`cell.flags`: `bit0` has_resource, `bit1` deposit_id>0, `bit2` visible_by player 1, `bit3` explored_by player 1, `bit4` occupant_kind == "building" (см. `building_id`), `bit5` entry_blocked. `fog_mask`: бит `i` соответствует `i`-му игроку в отсортированном `player_ids` мира (бит 0 = player 1) и равен 1, если клетка разведана или видима этому игроку.

### Юниты мира (`unit_count × 76` байт)

Порядок — по возрастанию `id`.

| offset | size | field |
|---:|---:|---|
| 0 | 4 | id u32 |
| 4 | 4 | owner u32 |
| 8 | 4 | sector_id u32 |
| 12 | 4 | cell_x i32 — макро-гекс |
| 16 | 4 | cell_y i32 — макро-гекс |
| 20 | 4 | next_x i32 — макро-гекс следующего микро-шага (== cell_x, если пути нет) |
| 24 | 4 | next_y i32 |
| 28 | 2 | order_code u16 |
| 30 | 1 | anim_state u8 |
| 31 | 1 | flags u8 |
| 32 | 2 | heading_deg u16 |
| 34 | 2 | carry_type resource_code u16 |
| 36 | 4 | move_progress f32 |
| 40 | 4 | hp f32 |
| 44 | 4 | max_hp f32 |
| 48 | 4 | satiety f32 |
| 52 | 4 | sleep_debt f32 |
| 56 | 4 | joy f32 |
| 60 | 4 | render_x f32 — непрерывная world_x (offset-координата макро-гекса) |
| 64 | 4 | render_y f32 — непрерывная world_z/world_y (offset-координата макро-гекса) |
| 68 | 4 | squad_id u32 |
| 72 | 2 | carry_amount u16 |
| 74 | 2 | reserved u16 = 0 |

`cell_x/cell_y` — макро-гекс юнита. `next_x/next_y` — макро-гекс следующей микро-клетки пути (равны
текущим, если пути нет). `move_progress` — прогресс внутри текущего **микро-шага** `[0,1]`.
`render_x/render_y` — непрерывная позиция: для малого гекса с локальным аксиальным смещением
`(dq,dr) = (mx-1, my-1)` макро-гекса `(x,y)` она равна `(x + (dq+dr/2)/3, y + dr/3)`; при движении —
линейная интерполяция к следующей микро-клетке по `move_progress`. `heading_deg` — направление на
следующую микро-клетку (0, если юнит стоит).
 Позиция в Unity: `OffsetToWorld(cell_x, cell_y) + ((render_x-cell_x)*Sqrt3, 0, (render_y-cell_y)*1.5)`.
Локальные `mx/my` в снапшот не пишутся: `dr = round((render_y-y)*3)`, `dq = (render_x-x)*3 - dr/2`,
`mx=dq+1`, `my=dr+1`. Глобальные аксиальные микро-координаты получаются через `micro_of`.

### Здания сектора (`building_count × 44` байта, по возрастанию id)

| offset | size | field |
|---:|---:|---|
| 0 | 4 | id u32 |
| 4 | 4 | colony_id u32 |
| 8 | 4 | owner u32 |
| 12 | 2 | building type code u16 |
| 14 | 2 | recipe_code u16 |
| 16 | 4 | cell_x i32 |
| 20 | 4 | cell_y i32 |
| 24 | 1 | footprint u8 |
| 25 | 1 | rotation_step u8 (0..5) |
| 26 | 1 | complete u8 |
| 27 | 1 | idle_code u8 |
| 28 | 1 | exhausted u8 |
| 29 | 1 | reserved u8 = 0 |
| 30 | 2 | reserved u16 = 0 |
| 32 | 4 | recipe_progress f32 |
| 36 | 4 | work_done f32 |
| 40 | 4 | work_required f32 |

### Залежи (`deposit_count` записей)

Группируются все клетки сектора с `deposit_id > 0` (включая одиночные поверхностные камни, у них `surface_stone=1`), сортировка по `deposit_id`. Запись:

| offset | size | field |
|---:|---:|---|
| 0 | 4 | deposit_id u32 |
| 4 | 2 | resource_code u16 |
| 6 | 1 | deposit_size u8 |
| 7 | 1 | surface_stone u8 |
| 8 | 4 | first_cell_x i32 |
| 12 | 4 | first_cell_y i32 |
| 16 | 4 | amount_per_hex f32 |
| 20 | 2 | cell_count u16 |
| 22 | 2 | reserved u16 = 0 |
| 24 | 4×n | n × (cell_x i16, cell_y i16) |

### Таблица провинций (в конце DCRS)

Сразу после залежей: `province_count u32` (24–30), затем `province_count × 24` байта, по возрастанию `id`:

| offset | size | field |
|---:|---:|---|
| 0 | 4 | id u32 (1..N) |
| 4 | 4 | owner u32 (0 = нейтральная; 1 = игрок) |
| 8 | 4 | contesting_faction_id u32 (0 = нет претендента) |
| 12 | 4 | control_progress f32 (0..1; полный захват за 240 тиков = один игровой день) |
| 16 | 4 | owner_presence f32 (присутствие текущего владельца) |
| 20 | 4 | challenger_presence f32 (присутствие лучшего претендента) |

Порядок блоков DCRS: заголовок → таблица ресурсов → клетки → юниты → здания → залежи → таблица провинций.
`cell.reserved` (offset 31) и `province.id` используют одну и ту же 1-based нумерацию: `reserved = 1..N`
означает принадлежность клетки провинции с этим id; `0` — океан/незаселённый остров.

## 2. Глобальная карта — `DCGM`

`dc_get_global_map_snapshot(handle, out, cap)`.

### Заголовок (48 байт)

| offset | size | field |
|---:|---:|---|
| 0 | 4 | magic `"DCGM"` |
| 4 | 2 | version = 1 |
| 6 | 2 | header_size = 48 |
| 8 | 8 | tick u64 |
| 16 | 4 | sector_count u32 |
| 20 | 2 | width u16 |
| 22 | 2 | height u16 |
| 24 | 4 | capital_sector_id i32 |
| 28 | 2 | resource_table_count u16 |
| 30 | 2 | building_type_table_count u16 |
| 32 | 4 | colony_count u32 |
| 36 | 4 | building_count u32 |
| 40 | 4 | unit_count u32 |
| 44 | 4 | route_count u32 |

Далее таблица ресурсов (строки) и таблица типов зданий (строки, в отсортированном порядке ключей `buildings.json`; код = позиция + 1). После таблиц — **один мировой сектор** (`sector_count = 1`, `id = 0`, `neighbor_count = 0`), затем **таблица провинций**, затем здания, юниты, маршруты. В DCGM: `sector_count = 1`, `width = 160`, `height = 120`, `capital_sector_id = 0`.

### Мировой сектор (фиксированная часть 49 байт, затем переменная)

| offset | size | field |
|---:|---:|---|
| 0 | 4 | sector id u32 = 0 (единственный мировой сектор) |
| 4 | 2 | hex q i16 = 0 |
| 6 | 2 | hex r i16 = 0 |
| 8 | 1 | biome_code u8 (биом столичной провинции) |
| 9 | 4 | owner u32 (владелец столичной провинции) |
| 13 | 4 | threat f32 |
| 17 | 1 | is_capital u8 = 1 |
| 18 | 1 | explored u8 (мир разведан player 1) |
| 19 | 1 | neighbor_count u8 = 0 |
| 20 | 1 | reserved u8 = 0 |
| 21 | 4 | colony_id u32 (0 = нет) |
| 25 | 2 | colony_cell_x i16 |
| 27 | 2 | colony_cell_y i16 |
| 29 | 1 | colony_stage u8 |
| 30 | 1 | reserved u8 = 0 |
| 31 | 2 | colony_population u16 |
| 33 | 4 | contesting_faction_id u32 (столичная провинция; 0 = нет) |
| 37 | 4 | owner_presence f32 (столичная провинция) |
| 41 | 4 | challenger_presence f32 (столичная провинция) |
| 45 | 4 | control_progress f32 (столичная провинция; 0..1) |

Затем `neighbor_count × u32` id соседей (в порядке `neighbors`), затем `width × height` мини-ячеек по 6 байт (row-major):

`terrain_code u8, height u8, elevation8 u8, explored u8, visible u8, province_id u8`.

`elevation8 = clamp(height × 42, 0..255)` — готовая яркость/подъём для диорамы; `explored/visible` — для player 1 (память и текущая видимость клетки); **последний байт мини-клетки = `province_id` 1..N (0 = океан)** — по нему красится тактическая карта.

### Таблица провинций DCGM

Сразу после клеток мирового сектора (до зданий): `province_count u32`, затем `province_count × 24` байта в
том же формате, что и в DCRS: `id u32, owner u32, contesting_faction_id u32, control_progress f32,
owner_presence f32, challenger_presence f32`. Порядок блоков DCGM: заголовок → таблица ресурсов → таблица
типов зданий → мировой сектор (49 байт + 0 соседей + 160×120×6 клеток) → таблица провинций → здания →
юниты → маршруты.

### Здания мира (`building_count × 36` байт, по возрастанию id)

| offset | size | field |
|---:|---:|---|
| 0 | 4 | id u32 |
| 4 | 4 | colony_id u32 |
| 8 | 4 | owner u32 |
| 12 | 4 | sector_id u32 |
| 16 | 2 | cell_x i16 |
| 18 | 2 | cell_y i16 |
| 20 | 2 | building type code u16 |
| 22 | 1 | complete u8 |
| 23 | 1 | reserved u8 = 0 |
| 24 | 4 | work_progress f32 (0..1; 1 для complete) |
| 28 | 4 | recipe_progress f32 |
| 32 | 2 | worker_slots u16 |
| 34 | 2 | storage_slots u16 |

### Юниты мира (`unit_count × 76` байт)

Тот же 76-байтовый формат, что и в DCRS (включая `sector_id = 0`, макро `cell_x/cell_y`, непрерывные
`render_x/render_y`, угол, анимацию, HP).

### Маршруты (`route_count` записей)

Запись есть **у каждого юнита** (`route_count == unit_count`): у стоящего без пути — одна точка (текущая
микро-позиция), у движущегося/патруля/`travel` — текущая микро-позиция и до 16 следующих микро-клеток из
`micro_path`. `target_sector` всегда `0`.

| offset | size | field |
|---:|---:|---|
| 0 | 4 | unit_id u32 |
| 4 | 4 | owner u32 |
| 8 | 4 | target_sector i32 |
| 12 | 2 | point_count u16 |
| 14 | 2 | reserved u16 = 0 |
| 16 | 12×n | точки |

Точка: `sector_id u32 = 0, global_q i16, global_r i16, local_x i16, local_y i16` (12 байт). `global_q/global_r` —
**макро-гекс** точки (`0..159`, `0..119`), `local_x/local_y` — микро-координаты внутри него (`0..2`).
Первая точка — текущая микро-позиция юнита, последующие — шаги `micro_path`.

## state_hash

`FNV-1a 64` (`offset=14695981039346656037`, `prime=1099511628211`) по последовательности, записанной `HashWriter`: seed, tick, clock, игроки/фракции, все клетки (террейн, `province_id`, ресурсы, залежи, occupancy IDs, dens), все провинции (id/owner/contesting/progress/presence/капитал/биом/клетки), животные, юниты (включая `mx/my`, `micro_path`, расписание/приоритеты/equipment/RNG-независимые таймеры), колонии/склады, здания/хранилища, рабочие задачи, отряды, дуэли, технологии/очереди исследований, разведка, очередь команд. Числа с плавающей точкой квантуются до 1e-4 (`round(v*10000)`). Системные RNG-состояния и визуальные имена в hash не входят.
