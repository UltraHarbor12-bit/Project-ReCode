#pragma once

namespace dwrd::runtime::audio {

struct AudioProfile {
    float volume = 1.0f;
    bool mute = false;
    bool enable_microphone = false; // Desactivado en PC por defecto para ahorrar recursos
};

AudioProfile default_audio_profile();

} // namespace dwrd::runtime::audio
