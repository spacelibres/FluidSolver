//! 用于工具链核验的运动学压力标量。

/// 有限的运动学压力（压力除以密度），单位为 m²/s²。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KinematicPressure(f64);

impl KinematicPressure {
    /// 输入为 NaN 或无穷时返回 `None`。
    pub fn from_m2_per_s2(value: f64) -> Option<Self> {
        value.is_finite().then_some(Self(value))
    }

    /// 计算 `self - reference`（m²/s²），溢出时返回 `None`。
    /// 两个输入同时加上大偏移量时，浮点舍入可能使压差消失。
    ///
    /// ```compile_fail,E0308
    /// use fluid_core::KinematicPressure;
    /// let p = KinematicPressure::from_m2_per_s2(1.0).unwrap();
    /// p.difference(0.0);
    /// ```
    pub fn difference(self, reference: Self) -> Option<Self> {
        Self::from_m2_per_s2(self.0 - reference.0)
    }

    /// 以 m²/s² 为单位读取数值。
    pub fn m2_per_s2(self) -> f64 {
        self.0
    }
}
