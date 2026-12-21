#include "gauge.hpp"
#include <iostream>

int main() {
    for (int sample : {-1, 12, 20, 84, 100, 102}) {
        const int level = gauge::percent(sample);
        std::cout << level << "%";
        if (gauge::is_low(level)) {
            std::cout << " low";
        } else if (gauge::is_full(level)) {
            std::cout << " full";
        }
        std::cout << '\n';
    }
}
