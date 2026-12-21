//! Reproduce the fixed NumPy default_rng sequences used by mood, Voltage and the noise texture.
//! One PCG64 stream for spectral sampling, one for each cage arc, then one for the noise.
//! Pairs are (state, inc) from np.random.PCG64(seed).state["state"] for
//! seed 0, 734..746 (exclusive) and 7. No runtime Python dependency.
const INITIAL: [(u128, u128); 14] = [
    (35399562948360463058890781895381311971, 87136372517582989555478159403783844777),
    (8748813787431083740341915124882884121, 86861737308978800839845225803890102953),
    (55523985016013397001864607869163130878, 192189468348739510965840292855984969917),
    (292721842012470180611496201595846321706, 77213257748787901358264856692433969155),
    (96368401715694352149623260318966550967, 317988302124424500836547347618717520627),
    (225985740363274455218129429377640603206, 67480044385872367712110354293282330831),
    (133972168307999384746462521043516807476, 158313756610131746696590482446979259289),
    (168926864479269072282707564443396133540, 151448654650092367079672972677430278095),
    (25899089847778370012924390927374532905, 171558086974921536261480074377039227079),
    (231501479214532367820413922344402531040, 163598691009940511785181917400415150283),
    (49915690850737664174717962227744484143, 234090984769477342796371258065792167809),
    (97703313116278786227721349061355592426, 44276293374793883254600208589307765759),
    (81524060912170244184103522784371245087, 89997498020241343054962874179417171323),
    (208745520555909116978795849195383758904, 261136684632268670825940853076396136793),
];

pub(crate) struct Stream {
    state: u128,
    inc: u128,
    high: Option<u32>,
}
impl Stream {
    pub fn tone() -> Self {
        Self::new(0)
    }
    pub fn arc(slot: usize) -> Self {
        Self::new(1 + slot)
    }
    pub fn noise() -> Self {
        Self::new(INITIAL.len() - 1)
    }
    fn new(i: usize) -> Self {
        let (state, inc) = INITIAL[i];
        Self { state, inc, high: None }
    }
    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_mul(47026247687942121848144207491837523525).wrapping_add(self.inc);
        let bits = (self.state >> 64) as u64 ^ self.state as u64;
        bits.rotate_right((self.state >> 122) as u32)
    }
    pub fn uniform(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * ((self.next() >> 11) as f64 / (1_u64 << 53) as f64)
    }
    /// Whole random bytes, as `integers(0, 256, dtype=uint8)` gives them.
    pub fn bytes(&mut self, count: usize) -> Vec<u8> {
        (0..count.div_ceil(8)).flat_map(|_| self.next().to_le_bytes()).take(count).collect()
    }
    pub fn index(&mut self, width: u32) -> usize {
        if width <= 1 {
            return 0;
        }
        loop {
            let v = self.high.take().unwrap_or_else(|| {
                let word = self.next();
                self.high = Some((word >> 32) as u32);
                word as u32
            });
            let scaled = v as u64 * width as u64;
            if scaled as u32 >= width.wrapping_neg() % width {
                return (scaled >> 32) as usize;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sampling_matches_the_numpy_reference() {
        let mut rng = Stream::tone();
        assert_eq!(std::array::from_fn::<_, 6, _>(|_| rng.index(1234567)), [1050152, 786371, 631032, 333069, 380036, 50584]);
        let mut arc = Stream::arc(0);
        for want in [0.71634426, 0.93343907, 0.56873888] {
            assert!((arc.uniform(0., 1.) - want).abs() < 1e-8);
        }
        let noise = Stream::noise().bytes(64 * 64 * 64 * 4);
        assert_eq!(noise[..12], [139, 74, 229, 241, 169, 65, 6, 160, 149, 106, 38, 175]);
        assert_eq!(noise[noise.len() - 4..], [30, 32, 217, 21]);
        assert_eq!(noise.iter().map(|&b| u64::from(b)).sum::<u64>(), 133663105);
    }
}
