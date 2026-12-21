//! Bake six independent dialogue stems with the local Portuguese voices.
use anyhow::{Result, ensure};
use windows::{
    Media::SpeechSynthesis::SpeechSynthesizer, Storage::Streams::DataReader,
    Win32::System::WinRT::*, core::HSTRING,
};
fn main() -> Result<()> {
    unsafe {
        RoInitialize(RO_INIT_MULTITHREADED)?;
    }
    let synth = SpeechSynthesizer::new()?;
    let voices = SpeechSynthesizer::AllVoices()?;
    let mut br = vec![];
    for i in 0..voices.Size()? {
        let v = voices.GetAt(i)?;
        if v.Language()?.to_string().starts_with("pt") {
            println!("{}", v.DisplayName()?);
            br.push(v);
        }
    }
    ensure!(!br.is_empty(), "Instale uma voz em português no Windows.");
    std::fs::create_dir_all("assets")?;
    for (i, (text, rate, pitch)) in [
        ("Gente, vocês estão vendo esse planeta?", 1.11, 0.97),
        ("Tô! Olha a minha lua cor de rosa!", 1.09, 1.09),
        ("E essa aurora aqui? Que linda!", 1.07, 1.16),
        ("Espera, passou uma estrela cadente!", 1.14, 0.93),
        ("Aqui também! Faz um pedido!", 1.15, 0.86),
        ("Já fiz. Mais uma partida com vocês!", 1.04, 1.02),
    ]
    .into_iter()
    .enumerate()
    {
        let voice = if matches!(i, 0 | 2 | 4) {
            "Daniel"
        } else {
            "Maria"
        };
        let v = br
            .iter()
            .find(|v| v.DisplayName().is_ok_and(|s| s.to_string().contains(voice)))
            .unwrap_or(&br[i % br.len()]);
        synth.SetVoice(v)?;
        synth.Options()?.SetSpeakingRate(rate)?;
        synth.Options()?.SetAudioPitch(pitch)?;
        let stream = synth
            .SynthesizeTextToStreamAsync(&HSTRING::from(text))?
            .join()?;
        let n = stream.Size()? as u32;
        let r = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
        let got = r.LoadAsync(n)?.join()?;
        let mut data = vec![0; got as usize];
        r.ReadBytes(&mut data)?;
        println!("{i}  {}  {} bytes", v.DisplayName()?, got);
        std::fs::write(format!("assets/{i}.wav"), data)?;
    }
    Ok(())
}
