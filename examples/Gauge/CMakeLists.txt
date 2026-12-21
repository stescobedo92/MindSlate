cmake_minimum_required(VERSION 3.16)
project(Gauge LANGUAGES CXX)

add_executable(gauge main.cpp gauge.cpp)
target_compile_features(gauge PRIVATE cxx_std_17)
