use serde_json::{json, Map, Value};

pub(super) fn decode_recent_battle_bin(bytes: &[u8]) -> Result<Value, String> {
    if bytes.is_empty() {
        return Err("battle record is empty".to_string());
    }
    decode_message(bytes, RECENT_BATTLE_INFO)
}

// ---- Minimal protobuf wire decoder -----------------------------------------

#[derive(Clone, Copy)]
struct FieldSpec {
    number: u32,
    name: &'static str,
    kind: Kind,
}

#[derive(Clone, Copy)]
enum Kind {
    Bool,
    Identifier,
    Int,
    Int64,
    IntMap,
    IntArrayMap,
    Nested(&'static [FieldSpec]),
    PackedInt,
    SelectionList,
    String,
    TalentDataMap,
}

enum WireValue {
    Varint(u64),
    Bytes(Vec<u8>),
}

struct WireField {
    number: u32,
    wire_type: u8,
    value: WireValue,
}

const SELECTION_DATA: &[FieldSpec] = &[
    FieldSpec {
        number: 1,
        name: "id",
        kind: Kind::Int,
    },
    FieldSpec {
        number: 2,
        name: "pendings",
        kind: Kind::PackedInt,
    },
    FieldSpec {
        number: 3,
        name: "selected",
        kind: Kind::Int,
    },
];

const BATTLE_TALENT_DATA: &[FieldSpec] = &[FieldSpec {
    number: 1,
    name: "commonParams",
    kind: Kind::PackedInt,
}];

const FATE_STRATEGY_DATA: &[FieldSpec] = &[
    FieldSpec {
        number: 1,
        name: "strategies",
        kind: Kind::SelectionList,
    },
    FieldSpec {
        number: 2,
        name: "counters",
        kind: Kind::IntMap,
    },
];

const LAST_ROUND: &[FieldSpec] = &[
    FieldSpec {
        number: 1,
        name: "life",
        kind: Kind::Int,
    },
    FieldSpec {
        number: 2,
        name: "extraMaxHp",
        kind: Kind::Int,
    },
    FieldSpec {
        number: 3,
        name: "exp",
        kind: Kind::Int,
    },
    FieldSpec {
        number: 4,
        name: "level",
        kind: Kind::Int,
    },
    FieldSpec {
        number: 5,
        name: "talents",
        kind: Kind::PackedInt,
    },
    FieldSpec {
        number: 6,
        name: "usedCards",
        kind: Kind::PackedInt,
    },
    FieldSpec {
        number: 7,
        name: "handCards",
        kind: Kind::PackedInt,
    },
    FieldSpec {
        number: 8,
        name: "talentTempDatas",
        kind: Kind::IntMap,
    },
    FieldSpec {
        number: 9,
        name: "permanentBuffTempDatas",
        kind: Kind::IntMap,
    },
    FieldSpec {
        number: 10,
        name: "unlockGrids",
        kind: Kind::Int,
    },
    FieldSpec {
        number: 15,
        name: "usedKeYinCards",
        kind: Kind::PackedInt,
    },
    FieldSpec {
        number: 16,
        name: "fateStrategies",
        kind: Kind::PackedInt,
    },
    FieldSpec {
        number: 17,
        name: "xianMoStrategies",
        kind: Kind::PackedInt,
    },
];

const PUBLIC_PLAYER: &[FieldSpec] = &[
    FieldSpec {
        number: 1,
        name: "uid",
        kind: Kind::Identifier,
    },
    FieldSpec {
        number: 2,
        name: "username",
        kind: Kind::String,
    },
    FieldSpec {
        number: 3,
        name: "life",
        kind: Kind::Int,
    },
    FieldSpec {
        number: 4,
        name: "extraMaxHp",
        kind: Kind::Int,
    },
    FieldSpec {
        number: 5,
        name: "exp",
        kind: Kind::Int,
    },
    FieldSpec {
        number: 6,
        name: "level",
        kind: Kind::Int,
    },
    FieldSpec {
        number: 8,
        name: "career",
        kind: Kind::Int,
    },
    FieldSpec {
        number: 11,
        name: "isMirror",
        kind: Kind::Bool,
    },
    FieldSpec {
        number: 12,
        name: "characterId",
        kind: Kind::Int,
    },
    FieldSpec {
        number: 13,
        name: "talents",
        kind: Kind::PackedInt,
    },
    FieldSpec {
        number: 14,
        name: "talentTempDatas",
        kind: Kind::IntMap,
    },
    FieldSpec {
        number: 17,
        name: "permanentBuffTempDatas",
        kind: Kind::IntMap,
    },
    FieldSpec {
        number: 22,
        name: "talentDatas",
        kind: Kind::TalentDataMap,
    },
    FieldSpec {
        number: 200,
        name: "lastRound",
        kind: Kind::Nested(LAST_ROUND),
    },
];

const XIAN_MO_DATA: &[FieldSpec] = &[
    FieldSpec {
        number: 1,
        name: "strategies",
        kind: Kind::SelectionList,
    },
    FieldSpec {
        number: 2,
        name: "counters",
        kind: Kind::IntMap,
    },
    FieldSpec {
        number: 3,
        name: "tempDatas",
        kind: Kind::IntMap,
    },
    FieldSpec {
        number: 6,
        name: "tempArrDatas",
        kind: Kind::IntArrayMap,
    },
];

const TALENT_RESONANCE_DATA: &[FieldSpec] = &[
    FieldSpec {
        number: 1,
        name: "selectionData",
        kind: Kind::Nested(SELECTION_DATA),
    },
    FieldSpec {
        number: 2,
        name: "hasRefresh",
        kind: Kind::Bool,
    },
    FieldSpec {
        number: 3,
        name: "refreshChance",
        kind: Kind::Int,
    },
    FieldSpec {
        number: 4,
        name: "refreshedIds",
        kind: Kind::PackedInt,
    },
];

const PRIVATE_PLAYER: &[FieldSpec] = &[
    FieldSpec {
        number: 1,
        name: "handCards",
        kind: Kind::PackedInt,
    },
    FieldSpec {
        number: 2,
        name: "usedCards",
        kind: Kind::PackedInt,
    },
    FieldSpec {
        number: 3,
        name: "unlockGrids",
        kind: Kind::Int,
    },
    FieldSpec {
        number: 10,
        name: "talentDatas",
        kind: Kind::TalentDataMap,
    },
    FieldSpec {
        number: 11,
        name: "talentResonanceData",
        kind: Kind::Nested(TALENT_RESONANCE_DATA),
    },
    FieldSpec {
        number: 19,
        name: "fateStrategyData",
        kind: Kind::Nested(FATE_STRATEGY_DATA),
    },
    FieldSpec {
        number: 20,
        name: "xianMoData",
        kind: Kind::Nested(XIAN_MO_DATA),
    },
];

const PLAYER_DATA: &[FieldSpec] = &[
    FieldSpec {
        number: 1,
        name: "public",
        kind: Kind::Nested(PUBLIC_PLAYER),
    },
    FieldSpec {
        number: 2,
        name: "private",
        kind: Kind::Nested(PRIVATE_PLAYER),
    },
];

const BATTLE_RESULT: &[FieldSpec] = &[
    FieldSpec {
        number: 1,
        name: "p1",
        kind: Kind::Nested(PLAYER_DATA),
    },
    FieldSpec {
        number: 2,
        name: "p2",
        kind: Kind::Nested(PLAYER_DATA),
    },
    FieldSpec {
        number: 3,
        name: "battleParams",
        kind: Kind::PackedInt,
    },
    FieldSpec {
        number: 4,
        name: "actorTurnCount",
        kind: Kind::Int,
    },
    FieldSpec {
        number: 5,
        name: "hpDelta",
        kind: Kind::Int,
    },
    FieldSpec {
        number: 6,
        name: "lifeDamage",
        kind: Kind::Int,
    },
    FieldSpec {
        number: 7,
        name: "round",
        kind: Kind::Int,
    },
    FieldSpec {
        number: 8,
        name: "firstPlayerId",
        kind: Kind::Identifier,
    },
    FieldSpec {
        number: 9,
        name: "winnerId",
        kind: Kind::Identifier,
    },
    FieldSpec {
        number: 16,
        name: "gameMode",
        kind: Kind::Int,
    },
    FieldSpec {
        number: 17,
        name: "subMode",
        kind: Kind::Int,
    },
    FieldSpec {
        number: 18,
        name: "seasonMechanism",
        kind: Kind::Int,
    },
];

const RECENT_BATTLE_INFO: &[FieldSpec] = &[
    FieldSpec {
        number: 2,
        name: "gameMode",
        kind: Kind::Int,
    },
    FieldSpec {
        number: 4,
        name: "beginTs",
        kind: Kind::Int64,
    },
    FieldSpec {
        number: 5,
        name: "endTs",
        kind: Kind::Int64,
    },
    FieldSpec {
        number: 8,
        name: "battleRank",
        kind: Kind::Int,
    },
    FieldSpec {
        number: 11,
        name: "version",
        kind: Kind::String,
    },
    FieldSpec {
        number: 18,
        name: "uid",
        kind: Kind::Identifier,
    },
    FieldSpec {
        number: 20,
        name: "codeId",
        kind: Kind::Int64,
    },
    FieldSpec {
        number: 24,
        name: "isVersusPractice",
        kind: Kind::Bool,
    },
    FieldSpec {
        number: 25,
        name: "subMode",
        kind: Kind::Int,
    },
    FieldSpec {
        number: 32,
        name: "xianFu",
        kind: Kind::Bool,
    },
    FieldSpec {
        number: 34,
        name: "script",
        kind: Kind::Int,
    },
    FieldSpec {
        number: 100,
        name: "roundStats",
        kind: Kind::Nested(BATTLE_RESULT),
    },
];

fn decode_message(bytes: &[u8], schema: &[FieldSpec]) -> Result<Value, String> {
    let mut object = Map::new();
    for field in parse_message(bytes)? {
        let Some(spec) = schema.iter().find(|spec| spec.number == field.number) else {
            continue;
        };
        match spec.kind {
            Kind::Bool => {
                let value = int32(varint_field(&field)?);
                object.insert(spec.name.to_string(), json!(value != 0));
            }
            Kind::Int => {
                let value = int32(varint_field(&field)?);
                object.insert(spec.name.to_string(), json!(value));
            }
            Kind::Int64 => {
                let value = varint_field(&field)?;
                object.insert(spec.name.to_string(), json!(value as i64));
            }
            Kind::Identifier | Kind::String => {
                let value = bytes_field(&field)?;
                let text = std::str::from_utf8(value)
                    .map_err(|error| format!("field {} is not UTF-8: {error}", spec.name))?;
                object.insert(spec.name.to_string(), json!(text));
            }
            Kind::PackedInt => {
                let values = decode_packed_ints(bytes_field(&field)?)?;
                object.insert(spec.name.to_string(), json!(values));
            }
            Kind::IntMap | Kind::IntArrayMap => {
                let (key, value) = decode_int_map(bytes_field(&field)?, spec.kind)?;
                let entry = object
                    .entry(spec.name.to_string())
                    .or_insert_with(|| json!({}));
                let map = entry.as_object_mut().ok_or("int map is not an object")?;
                map.insert(key.to_string(), value);
            }
            Kind::Nested(nested) => {
                let decoded = decode_message(bytes_field(&field)?, nested)?;
                if spec.name == "roundStats" {
                    let entry = object
                        .entry(spec.name.to_string())
                        .or_insert_with(|| json!([]));
                    let list = entry.as_array_mut().ok_or("roundStats is not an array")?;
                    list.push(decoded);
                } else {
                    object.insert(spec.name.to_string(), decoded);
                }
            }
            Kind::SelectionList => {
                let decoded = decode_message(bytes_field(&field)?, SELECTION_DATA)?;
                let entry = object
                    .entry(spec.name.to_string())
                    .or_insert_with(|| json!([]));
                let list = entry
                    .as_array_mut()
                    .ok_or("selection list is not an array")?;
                list.push(decoded);
            }
            Kind::TalentDataMap => {
                let decoded = decode_talent_data_map(bytes_field(&field)?)?;
                let entry = object
                    .entry(spec.name.to_string())
                    .or_insert_with(|| json!([]));
                let list = entry.as_array_mut().ok_or("talent map is not an array")?;
                list.push(decoded);
            }
        }
    }
    Ok(Value::Object(object))
}

fn parse_message(bytes: &[u8]) -> Result<Vec<WireField>, String> {
    let mut fields = Vec::new();
    let mut offset = 0usize;
    while offset < bytes.len() {
        let tag = read_varint(bytes, &mut offset)?;
        let number = u32::try_from(tag >> 3).map_err(|_| "protobuf field number overflow")?;
        let wire_type = (tag & 7) as u8;
        if number == 0 {
            return Err("protobuf field number 0 is invalid".to_string());
        }
        match wire_type {
            0 => {
                let value = read_varint(bytes, &mut offset)?;
                fields.push(WireField {
                    number,
                    wire_type,
                    value: WireValue::Varint(value),
                });
            }
            1 => {
                skip(bytes, &mut offset, 8)?;
            }
            2 => {
                let length = read_varint(bytes, &mut offset)?;
                let length = usize::try_from(length).map_err(|_| "protobuf field is too large")?;
                let end = offset
                    .checked_add(length)
                    .filter(|end| *end <= bytes.len())
                    .ok_or("protobuf field runs past the end of the record")?;
                fields.push(WireField {
                    number,
                    wire_type,
                    value: WireValue::Bytes(bytes[offset..end].to_vec()),
                });
                offset = end;
            }
            5 => {
                skip(bytes, &mut offset, 4)?;
            }
            other => return Err(format!("unsupported protobuf wire type {other}")),
        }
    }
    Ok(fields)
}

fn read_varint(bytes: &[u8], offset: &mut usize) -> Result<u64, String> {
    let mut value = 0u64;
    let mut shift = 0u32;
    while *offset < bytes.len() && shift < 70 {
        let byte = bytes[*offset];
        *offset += 1;
        value |= u64::from(byte & 0x7f) << shift;
        if byte < 0x80 {
            return Ok(value);
        }
        shift += 7;
    }
    Err("battle record contains a corrupt protobuf varint".to_string())
}

fn skip(bytes: &[u8], offset: &mut usize, size: usize) -> Result<(), String> {
    *offset = offset
        .checked_add(size)
        .filter(|end| *end <= bytes.len())
        .ok_or("protobuf field runs past the end of the record")?;
    Ok(())
}

fn varint_field(field: &WireField) -> Result<u64, String> {
    match (&field.value, field.wire_type) {
        (WireValue::Varint(value), 0) => Ok(*value),
        _ => Err(format!("field {} is not a varint", field.number)),
    }
}

fn bytes_field(field: &WireField) -> Result<&[u8], String> {
    match (&field.value, field.wire_type) {
        (WireValue::Bytes(value), 2) => Ok(value),
        _ => Err(format!("field {} is not length-delimited", field.number)),
    }
}

fn int32(value: u64) -> i64 {
    (value as u32 as i32) as i64
}

fn decode_packed_ints(bytes: &[u8]) -> Result<Vec<i64>, String> {
    let mut values = Vec::new();
    let mut offset = 0usize;
    while offset < bytes.len() {
        values.push(int32(read_varint(bytes, &mut offset)?));
    }
    Ok(values)
}

fn decode_int_map(bytes: &[u8], kind: Kind) -> Result<(i64, Value), String> {
    let mut key = 0i64;
    let mut scalar = 0i64;
    let mut elements = Vec::new();
    for field in parse_message(bytes)? {
        match field.number {
            1 => key = int32(varint_field(&field)?),
            2 if matches!(kind, Kind::IntArrayMap) => {
                // ProtoArrayInt32 wraps packed elements in its own field 1.
                for part in parse_message(bytes_field(&field)?)? {
                    if part.number == 1 {
                        elements.extend(decode_packed_ints(bytes_field(&part)?)?);
                    }
                }
            }
            2 => scalar = int32(varint_field(&field)?),
            _ => {}
        }
    }
    let value = if matches!(kind, Kind::IntArrayMap) {
        json!(elements)
    } else {
        json!(scalar)
    };
    Ok((key, value))
}

fn decode_talent_data_map(bytes: &[u8]) -> Result<Value, String> {
    let mut id = 0i64;
    let mut params = Map::new();
    for field in parse_message(bytes)? {
        match field.number {
            1 => id = int32(varint_field(&field)?),
            2 => {
                params = decode_message(bytes_field(&field)?, BATTLE_TALENT_DATA)?
                    .as_object()
                    .cloned()
                    .unwrap_or_default();
            }
            _ => {}
        }
    }
    let mut object = Map::new();
    object.insert("id".to_string(), json!(id));
    for (key, value) in params {
        object.insert(key, value);
    }
    Ok(Value::Object(object))
}
