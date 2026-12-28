# As a rider. #l_y is the car's floor. A rider is seen here a little late, so a little under it.
tag @s add arnis.lift_in
scoreboard players set @s arnis.lift_t 3
execute store result score #l_feet arnis run data get entity @s Pos[1] 10000
scoreboard players operation #l_feet arnis -= #l_y arnis
# Left behind: back onto the floor.
execute if score #l_feet arnis matches ..-16000 run tp @s ~ ~2 ~
# Slowly near the end, and for someone who jumped as the car left: the floor comes up to them.
scoreboard players set #l_slow arnis 0
execute if score #l_left arnis matches ..4000 run scoreboard players set #l_slow arnis 1
execute if score #l_feet arnis matches 2000.. run scoreboard players set #l_slow arnis 1
execute if score #l_slow arnis matches 0 run return run effect give @s minecraft:levitation 1 2 true
effect clear @s minecraft:levitation
effect give @s minecraft:levitation 1 0 true
