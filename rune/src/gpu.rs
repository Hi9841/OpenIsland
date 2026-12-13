use std::collections::HashMap;
use windows::Win32::System::Performance::*;

#[derive(Default)]
pub struct Meter {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
}
impl Meter {
    pub fn sample(&mut self, visible: bool) -> Option<u8> {
        if !visible {
            if !self.query.is_invalid() {
                *self = Self::default()
            }
            return None;
        }
        unsafe {
            if self.query.is_invalid() {
                if PdhOpenQueryW(None, 0, &mut self.query) != 0 {
                    return None;
                }
                if PdhAddEnglishCounterW(
                    self.query,
                    windows::core::w!(r"\GPU Engine(*)\Utilization Percentage"),
                    0,
                    &mut self.counter,
                ) != 0
                {
                    *self = Self::default();
                    return None;
                }
                PdhCollectQueryData(self.query);
                return None;
            }
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }
            let (mut bytes, mut count) = (0, 0);
            PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut bytes,
                &mut count,
                None,
            );
            if bytes == 0 || bytes > 16_777_216 {
                return None;
            }
            let mut entries = vec![
                PDH_FMT_COUNTERVALUE_ITEM_W::default();
                (bytes as usize)
                    .div_ceil(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>())
            ];
            if PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut bytes,
                &mut count,
                Some(entries.as_mut_ptr()),
            ) != 0
            {
                return None;
            }
            let mut engines = HashMap::new();
            for entry in entries.iter().take(count as usize) {
                if entry.FmtValue.CStatus > 1 || entry.szName.is_null() {
                    continue;
                }
                let Ok(name) = entry.szName.to_string() else {
                    continue;
                };
                let Some((_, engine)) = name.split_once("luid_") else {
                    continue;
                };
                *engines.entry(engine.to_owned()).or_insert(0.) +=
                    entry.FmtValue.Anonymous.doubleValue;
            }
            engines
                .into_values()
                .reduce(f64::max)
                .map(|value| value.round().clamp(0., 100.) as u8)
        }
    }
}
impl Drop for Meter {
    fn drop(&mut self) {
        if !self.query.is_invalid() {
            unsafe {
                PdhCloseQuery(self.query);
            }
        }
    }
}
