use godot::prelude::*;
use voxel_core::destruction::debris_budget::DebrisBudget;

#[derive(GodotClass)]
#[class(base=RefCounted, init, rename = RivenDebrisBudget)]
pub struct RivenDebrisBudgetGD {
    budget: DebrisBudget,
}

#[godot_api]
impl RivenDebrisBudgetGD {
    #[func]
    fn begin(
        &mut self,
        sites: i32,
        pixel_mm: i32,
        speed_mm_s: i32,
        available_bytes: i64,
        pressure: i32,
    ) -> VarDictionary {
        let mut out = VarDictionary::new();
        if sites < 0
            || pixel_mm < 0
            || speed_mm_s < 0
            || available_bytes < 0
            || !(0..=2).contains(&pressure)
        {
            return out;
        }
        if let Some(b) = self.budget.begin(
            sites as u32,
            pixel_mm as u32,
            speed_mm_s as u32,
            available_bytes as u64,
            pressure as u8,
        ) {
            out.set("pitch_mm", i64::from(b.pitch_mm));
            out.set("fragments", i64::from(b.fragments));
            out.set("buffer_bytes", b.buffer_bytes as i64);
        }
        out
    }

    #[func]
    fn advance(&mut self, elapsed_us: i64) -> i64 {
        i64::from(self.budget.advance(elapsed_us.max(0) as u64))
    }

    #[func]
    fn pending(&self) -> i64 {
        self.budget.pending() as i64
    }

    #[func]
    fn finish(&mut self, p95_us: i64) -> bool {
        self.budget.finish(p95_us.max(0) as u64)
    }
}
