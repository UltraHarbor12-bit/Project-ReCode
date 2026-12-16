#include "runtime/audio/audio_config.hpp"

namespace dwrd::runtime::audio {

AudioProfile default_audio_profile() {
    AudioProfile cfg{};
    cfg.volume = 1.0f;
    cfg.mute = false;
    cfg.enable_microphone = false;
    return cfg;
}

} // namespace dwrd::runtime::audio
