//! Преобразование X11 keycode в ASCII/управляющий символ.

pub fn keycode_to_char_simple(keycode: u8, state: u16) -> char {
    let shift = (state & 1) != 0;
    let c = match keycode {
        9 => '\x1b',
        22 => '\x08',
        36 => '\r',
        65 => ' ',
        10 => if shift { '!' } else { '1' },
        11 => if shift { '@' } else { '2' },
        12 => if shift { '#' } else { '3' },
        13 => if shift { '$' } else { '4' },
        14 => if shift { '%' } else { '5' },
        15 => if shift { '^' } else { '6' },
        16 => if shift { '&' } else { '7' },
        17 => if shift { '*' } else { '8' },
        18 => if shift { '(' } else { '9' },
        19 => if shift { ')' } else { '0' },
        20 => if shift { '_' } else { '-' },
        21 => if shift { '+' } else { '=' },
        24 => 'q', 25 => 'w', 26 => 'e', 27 => 'r', 28 => 't',
        29 => 'y', 30 => 'u', 31 => 'i', 32 => 'o', 33 => 'p',
        34 => if shift { '{' } else { '[' },
        35 => if shift { '}' } else { ']' },
        38 => 'a', 39 => 's', 40 => 'd', 41 => 'f', 42 => 'g',
        43 => 'h', 44 => 'j', 45 => 'k', 46 => 'l',
        47 => if shift { ':' } else { ';' },
        48 => if shift { '"' } else { '\'' },
        51 => if shift { '|' } else { '\\' },
        52 => 'z', 53 => 'x', 54 => 'c', 55 => 'v', 56 => 'b',
        57 => 'n', 58 => 'm',
        59 => if shift { '<' } else { ',' },
        60 => if shift { '>' } else { '.' },
        61 => if shift { '?' } else { '/' },
        _ => '\0',
    };
    if shift && c.is_ascii_lowercase() {
        c.to_ascii_uppercase()
    } else {
        c
    }
}
