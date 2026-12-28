# Heavier for the ride, so that the feet stay on the floor as it goes away under them.
scoreboard players set @s arnis.lift_t 3
execute if entity @s[tag=arnis.lift_in] run return 0
tag @s add arnis.lift_in
attribute @s minecraft:gravity modifier add arnis:lift 0.17 add_value
