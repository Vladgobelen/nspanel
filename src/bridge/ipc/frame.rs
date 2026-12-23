//! Фреймовый протокол: 4 байта длины (u32 big-endian) + payload.

use std::io;

/// Максимальный размер payload. Защита от злонамеренного peer'а.
pub const MAX_FRAME: usize = 16 * 1024 * 1024;

/// Разобрать накопленный буфер на готовые payload'ы.
///
/// Возвращает только полностью собранные фреймы; неполный хвост
/// остаётся в `buf`. Из `buf` удаляются только разобранные байты.
pub fn parse_frames(buf: &mut Vec<u8>) -> io::Result<Vec<Vec<u8>>> {
    let mut frames = Vec::new();
    let mut offset = 0;

    while buf.len() - offset >= 4 {
        let len = u32::from_be_bytes([
            buf[offset],
            buf[offset + 1],
            buf[offset + 2],
            buf[offset + 3],
        ]) as usize;

        if len > MAX_FRAME {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("frame too large: {len} > {MAX_FRAME}"),
            ));
        }

        if buf.len() - offset - 4 < len {
            break;
        }

        let payload = buf[offset + 4..offset + 4 + len].to_vec();
        frames.push(payload);
        offset += 4 + len;
    }

    if offset > 0 {
        buf.drain(..offset);
    }

    Ok(frames)
}

/// Собрать фрейм: 4 байта длины + payload.
pub fn build_frame(payload: &[u8]) -> io::Result<Vec<u8>> {
    if payload.len() > MAX_FRAME {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("payload too large: {} > {MAX_FRAME}", payload.len()),
        ));
    }
    let mut out = Vec::with_capacity(4 + payload.len());
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(payload);
    Ok(out)
}