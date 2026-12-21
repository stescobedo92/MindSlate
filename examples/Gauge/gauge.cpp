#include "gauge.hpp"
#include <algorithm>

namespace gauge {

int percent(int value) {
    return std::clamp(value, 0, 100);
}

bool is_low(int level) {
    return level < 15;
}

bool is_full(int level) {
    return level == 100;
}

}  // namespace gauge
