//! Windows Auto policy. All inputs are sampled locally; no hardware IDs.
const GIB: u64 = 1 << 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Profile {
    pub name: &'static str,
    pub generation: i32,
    pub prompt: i32,
}

pub fn select(cores: i32, total: u64, available: u64, battery: bool, busy: bool) -> Profile {
    let cores = cores.max(1);
    let balanced = (cores - 1).clamp(1, 8);
    let (name, generation, prompt) = if busy {
        let workers = (cores / 3).clamp(1, 4);
        ("Under load", workers, workers)
    } else if battery || total < 8 * GIB || available < 3 * GIB {
        let workers = (cores / 2).clamp(1, 4);
        ("Efficiency", workers, workers)
    } else if cores >= 6 && total >= 16 * GIB && available >= 8 * GIB {
        // Prompt evaluation parallelizes better than memory-bound decoding.
        ("Performance", balanced, cores.min(12))
    } else {
        ("Balanced", balanced.min(6), balanced.min(6))
    };
    Profile {
        name,
        generation,
        prompt,
    }
}

#[derive(Default)]
pub struct Pressure {
    busy: bool,
    consecutive: u8,
}

impl Pressure {
    pub fn update(&mut self, other_cpu: f32, total: u64, available: u64) -> bool {
        // Require sustained contention and a separate recovery threshold so
        // normal fluctuations don't repeatedly switch profiles.
        let change = if self.busy {
            other_cpu < 50.0 && available > (total / 8).clamp(2 * GIB, 6 * GIB)
        } else {
            other_cpu >= 75.0 || available < (total / 12).clamp(GIB, 3 * GIB)
        };
        self.consecutive = if change { self.consecutive + 1 } else { 0 };
        if self.consecutive == 3 {
            self.busy = !self.busy;
            self.consecutive = 0;
        }
        self.busy
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_scale_with_cpu_memory_and_power() {
        let laptop = select(6, 64 * GIB, 38 * GIB, false, false);
        assert_eq!(
            (laptop.name, laptop.generation, laptop.prompt),
            ("Performance", 5, 6)
        );
        assert_eq!(select(6, 64 * GIB, 38 * GIB, true, false).generation, 3);
        assert_eq!(select(6, 64 * GIB, 38 * GIB, false, true).generation, 2);
        assert_eq!(select(4, 8 * GIB, 5 * GIB, false, false).name, "Balanced");
        assert_eq!(
            select(8, 32 * GIB, 2 * GIB, false, false).name,
            "Efficiency"
        );
        assert_eq!(select(1, 4 * GIB, GIB, true, true).generation, 1);
        assert_eq!(select(64, 128 * GIB, 64 * GIB, false, false).prompt, 12);
    }

    #[test]
    fn spikes_do_not_flip_profiles() {
        let mut pressure = Pressure::default();
        for load in [95., 95., 40., 80., 80.] {
            assert!(!pressure.update(load, 16 * GIB, 8 * GIB));
        }
        assert!(pressure.update(80., 16 * GIB, 8 * GIB));
        for load in [60., 40., 40.] {
            assert!(pressure.update(load, 16 * GIB, 8 * GIB));
        }
        assert!(!pressure.update(40., 16 * GIB, 8 * GIB));
        for _ in 0..3 {
            pressure.update(0., 16 * GIB, GIB);
        }
        assert!(pressure.busy);
    }
}
