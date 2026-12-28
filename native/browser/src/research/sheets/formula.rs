//! A bounded arithmetic parser. Unsupported workbook formulas retain their cached values.
use serde_json::Value;
use std::collections::HashSet;
type Eval<T> = Result<T, &'static str>;
type Cell = (u64, u64);
struct Parser<'a, 'g> {
    src: &'a str,
    grid: &'g Value,
    active: &'a mut HashSet<Cell>,
    budget: &'a mut usize,
}
pub(super) fn calculate(grid: &Value, r: u64, c: u64) -> Eval<f64> {
    cell(grid, (r, c), &mut HashSet::new(), &mut 4096)
}
fn cell(grid: &Value, pos: Cell, active: &mut HashSet<Cell>, budget: &mut usize) -> Eval<f64> {
    if *budget == 0 || active.len() > 32 {
        return Err("#LIMIT!");
    }
    *budget -= 1;
    let v = &grid[pos.0.to_string()][pos.1.to_string()];
    if let Some(s) = v["f"].as_str() {
        if !active.insert(pos) {
            return Err("#REF!");
        }
        let src = s.strip_prefix('=').ok_or("#NAME?")?.to_ascii_uppercase();
        let mut p = Parser {
            src: &src,
            grid,
            active,
            budget,
        };
        let n = p.expr(0, 0)?;
        p.active.remove(&pos);
        if !p.src.trim().is_empty() || !n.is_finite() {
            return Err("#VALUE!");
        }
        return Ok(n);
    }
    match &v["v"] {
        Value::Null => Ok(0.),
        Value::String(s) => s.parse().map_err(|_| "#VALUE!"),
        n => n.as_f64().ok_or("#VALUE!"),
    }
}
impl Parser<'_, '_> {
    fn take(&mut self, c: char) -> bool {
        self.src = self.src.trim_start();
        if let Some(t) = self.src.strip_prefix(c) {
            self.src = t;
            true
        } else {
            false
        }
    }
    fn word(&mut self, accept: impl Fn(char) -> bool) -> String {
        let n = self
            .src
            .chars()
            .take_while(|c| accept(*c))
            .map(char::len_utf8)
            .sum();
        let (word, tail) = self.src.split_at(n);
        self.src = tail;
        word.into()
    }
    fn address(&mut self) -> Eval<Cell> {
        self.take('$');
        let label = self.word(|c| c.is_ascii_uppercase());
        let mut col = 0;
        for b in label.bytes() {
            col = col * 26 + u64::from(b - b'A' + 1);
            if col > 16384 {
                return Err("#REF!");
            }
        }
        self.take('$');
        let row = self
            .word(|c| c.is_ascii_digit())
            .parse::<u64>()
            .map_err(|_| "#NAME?")?;
        if row == 0 || row > 1000000 || col == 0 {
            return Err("#REF!");
        }
        Ok((row - 1, col - 1))
    }
    fn expr(&mut self, prec: u8, depth: u32) -> Eval<f64> {
        if depth > 32 || *self.budget == 0 {
            return Err("#LIMIT!");
        }
        *self.budget -= 1;
        let mut n = if self.take('(') {
            let x = self.expr(0, depth + 1)?;
            if !self.take(')') {
                return Err("#VALUE!");
            }
            x
        } else if self.take('-') {
            -self.expr(3, depth + 1)?
        } else if self.take('+') {
            self.expr(3, depth + 1)?
        } else if self
            .src
            .starts_with(|c: char| c.is_ascii_digit() || c == '.')
        {
            self.word(|c| c.is_ascii_digit() || c == '.')
                .parse()
                .map_err(|_| "#VALUE!")?
        } else {
            let saved = self.src;
            let name = self.word(|c| c.is_ascii_uppercase());
            if self.take('(') {
                self.function(&name, depth + 1)?
            } else {
                self.src = saved;
                let pos = self.address()?;
                cell(self.grid, pos, self.active, self.budget)?
            }
        };
        loop {
            self.src = self.src.trim_start();
            let Some(op) = self.src.chars().next() else {
                break;
            };
            let level = match op {
                '+' | '-' => 1,
                '*' | '/' => 2,
                '^' => 3,
                _ => break,
            };
            if level < prec {
                break;
            }
            self.src = &self.src[1..];
            let rhs = self.expr(level + u8::from(op != '^'), depth + 1)?;
            n = match op {
                '+' => n + rhs,
                '-' => n - rhs,
                '*' => n * rhs,
                '^' => n.powf(rhs),
                _ if rhs == 0. => return Err("#DIV/0!"),
                _ => n / rhs,
            }
        }
        Ok(n)
    }
    fn function(&mut self, name: &str, depth: u32) -> Eval<f64> {
        if !matches!(
            name,
            "SUM" | "AVERAGE" | "MIN" | "MAX" | "COUNT" | "ROUND" | "ABS"
        ) {
            return Err("#NAME?");
        }
        let mut nums = vec![];
        loop {
            let saved = self.src;
            if let Ok((r, c)) = self.address()
                && self.take(':')
            {
                let (end, col) = self.address()?;
                if end < r || col < c || (end - r + 1) * (col - c + 1) > *self.budget as u64 {
                    return Err("#LIMIT!");
                }
                for row in r..=end {
                    for column in c..=col {
                        if *self.budget == 0 {
                            return Err("#LIMIT!");
                        }
                        let v = &self.grid[row.to_string()][column.to_string()];
                        if v["f"].is_null() && !v["v"].is_number() {
                            *self.budget -= 1;
                            continue;
                        }
                        nums.push(cell(self.grid, (row, column), self.active, self.budget)?)
                    }
                }
            } else {
                self.src = saved;
                nums.push(self.expr(0, depth)?)
            }
            if self.take(')') {
                break;
            }
            if !self.take(',') {
                return Err("#VALUE!");
            }
        }
        match name {
            "SUM" => Ok(nums.iter().sum()),
            "COUNT" => Ok(nums.len() as f64),
            "AVERAGE" if !nums.is_empty() => Ok(nums.iter().sum::<f64>() / nums.len() as f64),
            "MIN" => Ok(nums.into_iter().reduce(f64::min).unwrap_or(0.)),
            "MAX" => Ok(nums.into_iter().reduce(f64::max).unwrap_or(0.)),
            "ABS" if nums.len() == 1 => Ok(nums[0].abs()),
            "ROUND" if nums.len() == 2 => {
                let factor = 10_f64.powf(nums[1].trunc());
                Ok((nums[0] * factor).round() / factor)
            }
            _ => Err("#VALUE!"),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn ranges_and_cycles() {
        let grid = json!({"0":{"0":{"v":3},"1":{"v":6},"2":{"f":"=SUM(A1:B1)+2*3"},"3":{"f":"=AVERAGE($A$1:C1)"},"4":{"f":"=F1"},"5":{"f":"=E1"},"6":{"f":"=SUM(A1:XFD99999)"}}});
        assert_eq!(calculate(&grid, 0, 2), Ok(15.));
        assert_eq!(calculate(&grid, 0, 3), Ok(8.));
        assert_eq!(calculate(&grid, 0, 4), Err("#REF!"));
        assert_eq!(calculate(&grid, 0, 6), Err("#LIMIT!"));
    }
}
