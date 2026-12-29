using System;
using System.Collections.Generic;
using DarkColony.Bridge;
using UnityEngine;

namespace DarkColony.UI
{
    public enum AudioChannel { Music = 0, Ambient = 1, Sfx = 2 }

    /// <summary>Pooled Music / Ambient / SFX channels with PlayerPrefs volume settings and procedural placeholder clips.</summary>
    public sealed class AudioManager : MonoBehaviour
    {
        private const int SfxPoolSize = 8;
        private GameBootstrap _ctx;
        private readonly AudioSource[] _sfxPool = new AudioSource[SfxPoolSize];
        private AudioSource _music, _ambient;
        private readonly float[] _volume = { 0.45f, 0.32f, 0.55f };
        private AudioClip _musicClip, _ambientClip, _clickClip, _confirmClip;
        private int _sfxNext;
        public float MasterSfxVolume => _volume[(int)AudioChannel.Sfx];
        public bool Bound { get; private set; }

        public void Bind(GameBootstrap context)
        {
            _ctx = context; if (Bound) return; Bound = true;
            for (int i = 0; i < 3; i++) _volume[i] = Mathf.Clamp01(PlayerPrefs.GetFloat("dc.volume." + i, _volume[i]));
            _music = CreateSource("Music", true); _ambient = CreateSource("Ambient", true);
            for (int i = 0; i < SfxPoolSize; i++) _sfxPool[i] = CreateSource("SfxPool_" + i, false);
            _musicClip = BuildPadClip("DarkColonyPad", 8f, 73.42f, 110f, 146.83f, 220f); _ambientClip = BuildWindClip("DarkColonyWind", 6f);
            _clickClip = BuildClick("DarkColonyClick", 680f, 0.10f, 0.19f); _confirmClip = BuildClick("DarkColonyConfirm", 430f, 0.24f, 0.24f);
            _music.clip = _musicClip; _ambient.clip = _ambientClip; ApplyVolumes(); _music.Play(); _ambient.Play();
        }
        private AudioSource CreateSource(string name, bool loop)
        {
            var go = new GameObject(name); go.transform.SetParent(transform, false); AudioSource s = go.AddComponent<AudioSource>(); s.playOnAwake = false; s.loop = loop; s.spatialBlend = 0f; s.ignoreListenerPause = true; return s;
        }
        public float GetVolume(AudioChannel channel) { return _volume[(int)channel]; }
        public void SetVolume(AudioChannel channel, float value)
        {
            value = Mathf.Clamp01(value); _volume[(int)channel] = value; PlayerPrefs.SetFloat("dc.volume." + (int)channel, value); PlayerPrefs.Save(); ApplyVolumes();
        }
        private void ApplyVolumes() { if (_music != null) _music.volume = _volume[(int)AudioChannel.Music] * 0.65f; if (_ambient != null) _ambient.volume = _volume[(int)AudioChannel.Ambient] * 0.65f; }
        public void PlayMusic() { if (_music != null && !_music.isPlaying) _music.Play(); }
        public void PlayAmbient() { if (_ambient != null && !_ambient.isPlaying) _ambient.Play(); }
        public void PlaySfx() { PlaySfx(_clickClip); }
        public void PlayConfirmSfx() { PlaySfx(_confirmClip); }
        private void PlaySfx(AudioClip clip)
        {
            if (clip == null) return; AudioSource s = _sfxPool[_sfxNext]; _sfxNext = (_sfxNext + 1) % SfxPoolSize; s.volume = _volume[(int)AudioChannel.Sfx]; s.PlayOneShot(clip);
        }
        public void SetMuted(bool muted) { AudioListener.volume = muted ? 0f : 1f; }

        // Procedural placeholder audio. Replace with authored AudioClips later without changing channel API.
        private static AudioClip BuildPadClip(string name, float seconds, params float[] freqs)
        {
            const int rate = 22050; int n = Mathf.RoundToInt(seconds * rate); float[] data = new float[n]; float increment = 1f / rate;
            for (int i = 0; i < n; i++)
            {
                float t = i * increment; float v = 0f; for (int f = 0; f < freqs.Length; f++) { float lfo = 0.55f + 0.45f * Mathf.Sin(t * (0.11f + f * 0.037f) + f); v += Mathf.Sin(2f * Mathf.PI * freqs[f] * t + Mathf.Sin(t * 0.25f) * 0.6f) * lfo / (f + 1.2f); }
                v = v * 0.11f * (0.75f + 0.25f * Mathf.Sin(t * 0.27f)); data[i] = v;
            }
            var clip = AudioClip.Create(name, n, 1, rate, false); clip.SetData(data, 0); return clip;
        }
        private static AudioClip BuildWindClip(string name, float seconds)
        {
            const int rate = 22050; int n = Mathf.RoundToInt(seconds * rate); float[] data = new float[n]; uint seed = 0xDC2026u; float smooth = 0f, slow = 0f;
            for (int i = 0; i < n; i++)
            {
                seed = seed * 1664525u + 1013904223u; float white = ((seed >> 8) & 0xFFFF) / 32768f - 1f; smooth += (white - smooth) * 0.035f; slow += (white - slow) * 0.004f; float t = i / (float)rate;
                float envelope = 0.45f + 0.3f * Mathf.Sin(t * 2f * Mathf.PI / seconds * 1f) + 0.15f * Mathf.Sin(t * 2f * Mathf.PI / seconds * 2f + 1.1f); data[i] = (smooth - slow) * 0.18f * Mathf.Clamp01(envelope);
            }
            var clip = AudioClip.Create(name, n, 1, rate, false); clip.SetData(data, 0); return clip;
        }
        private static AudioClip BuildClick(string name, float frequency, float seconds, float amplitude)
        {
            const int rate = 22050; int n = Mathf.RoundToInt(seconds * rate); float[] data = new float[n];
            for (int i = 0; i < n; i++) { float t = i / (float)rate; float env = Mathf.Exp(-t * 26f); data[i] = Mathf.Sin(2f * Mathf.PI * frequency * t * (1f + 0.5f * t / seconds)) * env * amplitude; }
            var clip = AudioClip.Create(name, n, 1, rate, false); clip.SetData(data, 0); return clip;
        }
    }
}
