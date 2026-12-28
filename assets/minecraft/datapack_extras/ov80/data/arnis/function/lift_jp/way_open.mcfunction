function arnis:lift_jp/side
execute if score #l_back arnis matches 0 run fill ^-0.5 ^5 ^2 ^0.5 ^7 ^2 minecraft:air replace minecraft:barrier
execute if score #l_back arnis matches 1 run fill ^-0.5 ^5 ^-2 ^0.5 ^7 ^-2 minecraft:air replace minecraft:barrier
