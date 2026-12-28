# As and at someone who was carried. The car keeps the count up while it carries them.
scoreboard players remove @s arnis.lift_t 1
execute if score @s arnis.lift_t matches 1.. run return 0
attribute @s minecraft:gravity modifier remove arnis:lift
effect clear @s minecraft:levitation
tag @s remove arnis.lift_in
# Back after leaving the game half way: the car has gone on, so to the car.
tag @s add arnis.lift_lost
execute as @e[type=item_display,tag=arnis.lift_car,distance=..200] at @s run function arnis:lift_jp/find
tag @s remove arnis.lift_lost
