# The doors are shut. On in the same direction while a floor there is on the list, else back, else wait.
scoreboard players set #l_up arnis 0
scoreboard players set #l_down arnis 0
execute as @e[type=marker,tag=arnis.lift_floor,scores={arnis.lift_q=1}] if score @s arnis.lift = #l_id arnis if score @s arnis.lift_f > #l_f arnis run scoreboard players set #l_up arnis 1
execute as @e[type=marker,tag=arnis.lift_floor,scores={arnis.lift_q=1}] if score @s arnis.lift = #l_id arnis if score @s arnis.lift_f < #l_f arnis run scoreboard players set #l_down arnis 1
execute if score #l_up arnis matches 0 if score #l_down arnis matches 0 run scoreboard players set @s arnis.lift_d 0
execute if score #l_up arnis matches 0 if score #l_down arnis matches 0 run function arnis:lift_jp/signs
execute if score #l_up arnis matches 0 if score #l_down arnis matches 0 run return run scoreboard players set @s arnis.lift_s 0
execute if score @s arnis.lift_d matches -1 if score #l_down arnis matches 1 run return run function arnis:lift_jp/go_down
execute if score #l_up arnis matches 1 run return run function arnis:lift_jp/go_up
function arnis:lift_jp/go_down
