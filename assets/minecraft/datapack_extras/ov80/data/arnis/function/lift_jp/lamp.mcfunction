scoreboard players operation #l_f2 arnis = @s arnis.lift_f
scoreboard players set #l_on arnis 0
execute as @e[type=marker,tag=arnis.lift_floor] if score @s arnis.lift = #l_id arnis if score @s arnis.lift_f = #l_f2 arnis run scoreboard players operation #l_on arnis = @s arnis.lift_q
execute if score #l_on arnis = @s arnis.lift_q run return 0
scoreboard players operation @s arnis.lift_q = #l_on arnis
execute if score #l_on arnis matches 1 run data merge entity @s {block_state:{Name:"minecraft:orange_concrete"},brightness:{sky:15,block:15}}
execute if score #l_on arnis matches 0 run data merge entity @s {block_state:{Name:"minecraft:white_concrete"},brightness:{sky:12,block:12}}
