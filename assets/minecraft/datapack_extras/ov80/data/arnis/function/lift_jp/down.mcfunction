execute if score @s arnis.lift_t matches 3 at @e[type=marker,tag=arnis.lift_floor] if score @n[type=marker,tag=arnis.lift_floor,distance=..0.1] arnis.lift = #l_id arnis run function arnis:lift_jp/floor_off
scoreboard players operation #l_reach arnis = #l_y arnis
scoreboard players remove #l_reach arnis 6000
scoreboard players operation #l_goal arnis = @s arnis.lift_y
execute as @e[type=marker,tag=arnis.lift_floor,scores={arnis.lift_q=1}] if score @s arnis.lift = #l_id arnis if score @s arnis.lift_y <= #l_reach arnis run scoreboard players operation #l_goal arnis > @s arnis.lift_y
scoreboard players operation @s arnis.lift_y = #l_goal arnis
scoreboard players operation #l_left arnis = #l_y arnis
scoreboard players operation #l_left arnis -= #l_goal arnis
function arnis:lift_jp/heavy
execute if score @s arnis.lift_t matches ..2 run return 0
execute if score #l_left arnis matches 6001.. run scoreboard players remove #l_y arnis 1361
execute if score #l_left arnis matches ..6000 run scoreboard players remove #l_y arnis 454
execute if score #l_y arnis <= #l_goal arnis run return run function arnis:lift_jp/reach
function arnis:lift_jp/put
